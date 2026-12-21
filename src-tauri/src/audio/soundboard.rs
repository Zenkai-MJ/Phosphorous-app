use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::Arc;
use std::thread;

use cpal::traits::{DeviceTrait, StreamTrait};
use cpal::{Sample, SampleFormat, Stream, StreamConfig};
use parking_lot::Mutex;

use super::decoder::{decode_audio_file, DecodedAudio};
use super::devices::resolve_output_device;
use super::{ActivePlaybackInfo, AudioError};

struct AtomicF32(AtomicU32);
impl AtomicF32 {
    fn new(v: f32) -> Self {
        Self(AtomicU32::new(v.to_bits()))
    }
    fn load(&self) -> f32 {
        f32::from_bits(self.0.load(Ordering::Relaxed))
    }
    fn store(&self, v: f32) {
        self.0.store(v.to_bits(), Ordering::Relaxed);
    }
}

struct PlayingVoice {
    clip_id: String,
    audio: Arc<DecodedAudio>,
    frame_pos: f64,
    clip_volume: f32,
}

struct SharedMixerState {
    master_volume: AtomicF32,
    voices: Mutex<Vec<PlayingVoice>>,
    virtual_voices: Mutex<Vec<PlayingVoice>>,
    decoded_cache: Mutex<HashMap<String, Arc<DecodedAudio>>>,
}

enum MixerCmd {
    EnsureOutput {
        device_id: Option<String>,
        virtual_device_id: Option<String>,
        reply: Sender<Result<(), AudioError>>,
    },
    SetOutputDevice {
        device_id: Option<String>,
        reply: Sender<Result<(), AudioError>>,
    },
    SetVirtualDevice {
        device_id: Option<String>,
        reply: Sender<Result<(), AudioError>>,
    },
}

pub struct SoundboardEngine {
    shared: Arc<SharedMixerState>,
    tx: Sender<MixerCmd>,
}

impl SoundboardEngine {
    pub fn new(master_volume: f32) -> Self {
        let shared = Arc::new(SharedMixerState {
            master_volume: AtomicF32::new(master_volume.clamp(0.0, 1.5)),
            voices: Mutex::new(Vec::new()),
            virtual_voices: Mutex::new(Vec::new()),
            decoded_cache: Mutex::new(HashMap::new()),
        });

        let (tx, rx) = mpsc::channel::<MixerCmd>();
        let worker_shared = Arc::clone(&shared);

        thread::Builder::new()
            .name("phosphorous-soundboard-mixer".to_string())
            .spawn(move || mixer_worker_loop(worker_shared, rx))
            .expect("Failed to spawn soundboard mixer thread");

        Self { shared, tx }
    }

    pub fn set_output_device(&self, device_id: Option<String>) -> Result<(), AudioError> {
        let (reply, rx) = mpsc::channel();
        self.tx
            .send(MixerCmd::SetOutputDevice { device_id, reply })
            .map_err(|_| AudioError::StreamError("Soundboard thread unavailable".into()))?;
        rx.recv()
            .map_err(|_| AudioError::StreamError("Soundboard thread disconnected".into()))?
    }

    pub fn set_virtual_device(&self, device_id: Option<String>) -> Result<(), AudioError> {
        let (reply, rx) = mpsc::channel();
        self.tx
            .send(MixerCmd::SetVirtualDevice { device_id, reply })
            .map_err(|_| AudioError::StreamError("Soundboard thread unavailable".into()))?;
        rx.recv()
            .map_err(|_| AudioError::StreamError("Soundboard thread disconnected".into()))?
    }

    pub fn cache_decoded(&self, clip_id: String, decoded: DecodedAudio) {
        self.shared
            .decoded_cache
            .lock()
            .insert(clip_id, Arc::new(decoded));
    }

    pub fn evict_cache(&self, clip_id: &str) {
        self.shared.decoded_cache.lock().remove(clip_id);
        self.stop_clip(clip_id);
    }

    pub fn set_master_volume(&self, volume: f32) {
        self.shared.master_volume.store(volume.clamp(0.0, 1.5));
    }

    pub fn set_clip_volume(&self, clip_id: &str, volume: f32) {
        let clamped = volume.clamp(0.0, 1.5);
        for voice in self.shared.voices.lock().iter_mut() {
            if voice.clip_id == clip_id {
                voice.clip_volume = clamped;
            }
        }
        for voice in self.shared.virtual_voices.lock().iter_mut() {
            if voice.clip_id == clip_id {
                voice.clip_volume = clamped;
            }
        }
    }

    pub fn play_clip(
        &self,
        clip_id: &str,
        file_path: PathBuf,
        clip_volume: f32,
        output_device_id: Option<String>,
        virtual_device_id: Option<String>,
    ) -> Result<(), AudioError> {
        // Avoid duplicating onto same physical device if user picked identical endpoint
        let effective_virtual = virtual_device_id.filter(|v| Some(v) != output_device_id.as_ref());

        // Ensure output stream(s) are open on the selected device(s)
        let (reply, rx) = mpsc::channel();
        self.tx
            .send(MixerCmd::EnsureOutput {
                device_id: output_device_id,
                virtual_device_id: effective_virtual.clone(),
                reply,
            })
            .map_err(|_| AudioError::StreamError("Soundboard thread unavailable".into()))?;
        rx.recv()
            .map_err(|_| AudioError::StreamError("Soundboard thread disconnected".into()))??;

        // Fetch from cache or decode from disk
        let decoded = {
            let cached = self.shared.decoded_cache.lock().get(clip_id).cloned();
            if let Some(audio) = cached {
                audio
            } else {
                let fresh = Arc::new(decode_audio_file(&file_path)?);
                self.shared
                    .decoded_cache
                    .lock()
                    .insert(clip_id.to_string(), Arc::clone(&fresh));
                fresh
            }
        };

        // Restart clip if it is already playing, otherwise add it to the active mix
        {
            let mut voices = self.shared.voices.lock();
            voices.retain(|v| v.clip_id != clip_id);
            voices.push(PlayingVoice {
                clip_id: clip_id.to_string(),
                audio: Arc::clone(&decoded),
                frame_pos: 0.0,
                clip_volume: clip_volume.clamp(0.0, 1.5),
            });
        }

        if effective_virtual.is_some() {
            let mut v_voices = self.shared.virtual_voices.lock();
            v_voices.retain(|v| v.clip_id != clip_id);
            v_voices.push(PlayingVoice {
                clip_id: clip_id.to_string(),
                audio: decoded,
                frame_pos: 0.0,
                clip_volume: clip_volume.clamp(0.0, 1.5),
            });
        }

        Ok(())
    }

    pub fn stop_clip(&self, clip_id: &str) {
        self.shared.voices.lock().retain(|v| v.clip_id != clip_id);
        self.shared
            .virtual_voices
            .lock()
            .retain(|v| v.clip_id != clip_id);
    }

    pub fn stop_all(&self) {
        self.shared.voices.lock().clear();
        self.shared.virtual_voices.lock().clear();
    }

    pub fn sending_clips(&self) -> bool {
        self.shared.master_volume.load() > 0.0
            && self.shared.virtual_voices.lock().iter().any(|v| v.clip_volume > 0.0)
    }

    pub fn active_playbacks(&self) -> Vec<ActivePlaybackInfo> {
        let voices = self.shared.voices.lock();
        voices
            .iter()
            .map(|v| {
                let total_frames = (v.audio.stereo_samples.len() / 2).max(1) as f64;
                let progress = (v.frame_pos / total_frames).clamp(0.0, 1.0) as f32;
                let pos_secs = v.frame_pos / v.audio.sample_rate.max(1) as f64;
                ActivePlaybackInfo {
                    clip_id: v.clip_id.clone(),
                    position_secs: pos_secs.min(v.audio.duration_secs),
                    duration_secs: v.audio.duration_secs,
                    progress,
                }
            })
            .collect()
    }
}

#[allow(unused_assignments, unused_variables)]
fn mixer_worker_loop(shared: Arc<SharedMixerState>, rx: mpsc::Receiver<MixerCmd>) {
    let mut output_stream: Option<Stream> = None;
    let mut current_device_id: Option<String> = None;
    let mut virtual_stream: Option<Stream> = None;
    let mut current_virtual_id: Option<String> = None;

    while let Ok(cmd) = rx.recv() {
        match cmd {
            MixerCmd::EnsureOutput {
                device_id,
                virtual_device_id,
                reply,
            } => {
                if output_stream.is_none() || device_id != current_device_id {
                    output_stream = None;
                    match open_mixer_stream(device_id.as_deref(), Arc::clone(&shared), false) {
                        Ok((stream, resolved_id)) => {
                            output_stream = Some(stream);
                            current_device_id = Some(resolved_id);
                        }
                        Err(e) => {
                            let _ = reply.send(Err(e));
                            continue;
                        }
                    }
                }

                if virtual_device_id != current_virtual_id {
                    virtual_stream = None;
                    current_virtual_id = None;
                    shared.virtual_voices.lock().clear();
                    if let Some(ref vid) = virtual_device_id {
                        match open_mixer_stream(Some(vid.as_str()), Arc::clone(&shared), true) {
                            Ok((v_stream, resolved_vid)) => {
                                virtual_stream = Some(v_stream);
                                current_virtual_id = Some(resolved_vid);
                            }
                            Err(e) => {
                                let _ = reply.send(Err(e));
                                continue;
                            }
                        }
                    }
                }

                let _ = reply.send(Ok(()));
            }
            MixerCmd::SetOutputDevice { device_id, reply } => {
                output_stream = None;
                current_device_id = None;
                match open_mixer_stream(device_id.as_deref(), Arc::clone(&shared), false) {
                    Ok((stream, resolved_id)) => {
                        output_stream = Some(stream);
                        current_device_id = Some(resolved_id);
                        let _ = reply.send(Ok(()));
                    }
                    Err(e) => {
                        let _ = reply.send(Err(e));
                    }
                }
            }
            MixerCmd::SetVirtualDevice { device_id, reply } => {
                virtual_stream = None;
                current_virtual_id = None;
                shared.virtual_voices.lock().clear();
                let Some(vid) = device_id.filter(|s| !s.is_empty()) else {
                    let _ = reply.send(Ok(()));
                    continue;
                };
                match open_mixer_stream(Some(vid.as_str()), Arc::clone(&shared), true) {
                    Ok((stream, resolved_id)) => {
                        virtual_stream = Some(stream);
                        current_virtual_id = Some(resolved_id);
                        let _ = reply.send(Ok(()));
                    }
                    Err(e) => {
                        let _ = reply.send(Err(e));
                    }
                }
            }
        }
    }
}

fn open_mixer_stream(
    device_id: Option<&str>,
    shared: Arc<SharedMixerState>,
    is_virtual: bool,
) -> Result<(Stream, String), AudioError> {
    let (device, info) = if is_virtual {
        super::devices::resolve_virtual_output(device_id)?
    } else {
        resolve_output_device(device_id)?
    };
    let supported = device
        .default_output_config()
        .map_err(|e| AudioError::StreamError(format!("Failed to read output config: {e}")))?;

    let sample_format = supported.sample_format();
    let config: StreamConfig = supported.into();
    let channels = config.channels.max(1) as usize;
    let out_rate = config.sample_rate.0.max(8_000) as f64;

    let mix_frames = move |frames: usize, stereo_out: &mut Vec<(f32, f32)>| {
        stereo_out.clear();
        stereo_out.resize(frames, (0.0, 0.0));

        let master = shared.master_volume.load();
        let voices_lock = if is_virtual {
            &shared.virtual_voices
        } else {
            &shared.voices
        };
        let Some(mut voices) = voices_lock.try_lock() else {
            return;
        };

        if voices.is_empty() {
            return;
        }

        for voice in voices.iter_mut() {
            let samples = &voice.audio.stereo_samples;
            let total_frames = samples.len() / 2;
            if total_frames == 0 {
                continue;
            }
            let step = voice.audio.sample_rate.max(8_000) as f64 / out_rate;
            let gain = voice.clip_volume * master;

            for out_slot in stereo_out.iter_mut() {
                let idx = voice.frame_pos as usize;
                if idx >= total_frames {
                    break;
                }
                let frac = (voice.frame_pos - idx as f64) as f32;
                let next_idx = (idx + 1).min(total_frames - 1);

                let l0 = samples[idx * 2];
                let r0 = samples[idx * 2 + 1];
                let l1 = samples[next_idx * 2];
                let r1 = samples[next_idx * 2 + 1];

                out_slot.0 += (l0 + (l1 - l0) * frac) * gain;
                out_slot.1 += (r0 + (r1 - r0) * frac) * gain;
                voice.frame_pos += step;
            }
        }

        // Remove finished clips cleanly
        voices.retain(|v| (v.frame_pos as usize) < (v.audio.stereo_samples.len() / 2));

        // Soft limiter to prevent harsh clipping when layering multiple clips
        for slot in stereo_out.iter_mut() {
            slot.0 = soft_clip(slot.0);
            slot.1 = soft_clip(slot.1);
        }
    };

    let err_fn = |err: cpal::StreamError| {
        eprintln!("Soundboard mixer stream error: {err}");
    };

    let stream = match sample_format {
        SampleFormat::F32 => {
            let mut stereo = Vec::with_capacity(1024);
            device.build_output_stream(
                &config,
                move |data: &mut [f32], _| {
                    let frames = data.len() / channels;
                    mix_frames(frames, &mut stereo);
                    for (frame, &(l, r)) in data.chunks_mut(channels).zip(stereo.iter()) {
                        if channels == 1 {
                            frame[0] = (l + r) * 0.5;
                        } else {
                            frame[0] = l;
                            frame[1] = r;
                            for extra in frame.iter_mut().skip(2) {
                                *extra = 0.0;
                            }
                        }
                    }
                },
                err_fn,
                None,
            )
        }
        SampleFormat::I16 => {
            let mut stereo = Vec::with_capacity(1024);
            device.build_output_stream(
                &config,
                move |data: &mut [i16], _| {
                    let frames = data.len() / channels;
                    mix_frames(frames, &mut stereo);
                    for (frame, &(l, r)) in data.chunks_mut(channels).zip(stereo.iter()) {
                        if channels == 1 {
                            frame[0] = ((l + r) * 0.5).to_sample();
                        } else {
                            frame[0] = l.to_sample();
                            frame[1] = r.to_sample();
                            for extra in frame.iter_mut().skip(2) {
                                *extra = 0;
                            }
                        }
                    }
                },
                err_fn,
                None,
            )
        }
        SampleFormat::U16 => {
            let mut stereo = Vec::with_capacity(1024);
            device.build_output_stream(
                &config,
                move |data: &mut [u16], _| {
                    let frames = data.len() / channels;
                    mix_frames(frames, &mut stereo);
                    for (frame, &(l, r)) in data.chunks_mut(channels).zip(stereo.iter()) {
                        if channels == 1 {
                            frame[0] = ((l + r) * 0.5).to_sample();
                        } else {
                            frame[0] = l.to_sample();
                            frame[1] = r.to_sample();
                            for extra in frame.iter_mut().skip(2) {
                                *extra = u16::MAX / 2;
                            }
                        }
                    }
                },
                err_fn,
                None,
            )
        }
        other => {
            return Err(AudioError::StreamError(format!(
                "Unsupported output sample format: {other:?}"
            )));
        }
    }
    .map_err(|e| AudioError::StreamError(format!("Could not open soundboard stream: {e}")))?;

    stream
        .play()
        .map_err(|e| AudioError::StreamError(format!("Could not start soundboard stream: {e}")))?;

    Ok((stream, info.id))
}

#[inline]
fn soft_clip(x: f32) -> f32 {
    if x.abs() <= 0.85 {
        x
    } else {
        x.tanh()
    }
}

#[test]
fn clip_status_tracks_the_virtual_mix_independently_of_local_playback() {
    let board = SoundboardEngine::new(1.);
    let make_clip = || PlayingVoice {
        clip_id: "test".into(),
        audio: Arc::new(DecodedAudio {
            stereo_samples: vec![0.2; 32],
            sample_rate: 48000,
            original_channels: 2,
            duration_secs: 16. / 48000.,
            waveform: vec![],
        }),
        frame_pos: 0.,
        clip_volume: 1.,
    };
    board.shared.voices.lock().push(make_clip());
    assert!(!board.sending_clips());
    board.shared.virtual_voices.lock().push(make_clip());
    assert!(board.sending_clips());
    board.set_master_volume(0.);
    assert!(!board.sending_clips());
    board.set_master_volume(1.);
    board.set_clip_volume("test", 0.);
    assert!(!board.sending_clips());
    board.set_clip_volume("test", 1.);
    assert!(board.sending_clips());
    board.stop_clip("test");
    assert!(!board.sending_clips());
}
