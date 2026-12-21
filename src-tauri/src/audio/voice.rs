use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::Arc;
use std::thread;

use cpal::traits::{DeviceTrait, StreamTrait};
use cpal::{Sample, SampleFormat, Stream, StreamConfig};
use parking_lot::Mutex;
use ringbuf::traits::{Consumer, Producer, Split};
use ringbuf::HeapRb;

use super::devices::{resolve_input_device, resolve_output_device};
use super::{AudioError, VoiceStatus};

const MAX_TEST_RECORD_SECS: usize = 6;
const WAVEFORM_POINTS: usize = 48;

#[derive(Debug, Clone)]
pub struct VoiceTelemetrySnapshot {
    pub mic_active: bool,
    pub mic_muted: bool,
    pub monitoring: bool,
    pub virtual_mic_enabled: bool,
    pub test_recording: bool,
    pub test_playing: bool,
    pub has_test_recording: bool,
    pub test_recording_secs: f32,
    pub input_level: f32,
    pub output_level: f32,
    pub input_db: f32,
    pub output_db: f32,
    pub clipping: bool,
    pub waveform: Vec<f32>,
}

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

struct SharedVoiceState {
    mic_active: AtomicBool,
    mic_muted: AtomicBool,
    monitoring: AtomicBool,
    virtual_mic_enabled: AtomicBool,
    phone_mic_mode: AtomicBool,
    phone_sample_rate: AtomicU32,
    last_phone_audio: Mutex<Option<std::time::Instant>>,
    test_recording: AtomicBool,
    test_playing: AtomicBool,
    mic_volume: AtomicF32,
    output_volume: AtomicF32,

    // Real-time meter values written by audio callback, read by telemetry ticker
    input_rms: AtomicF32,
    output_rms: AtomicF32,
    clipping: AtomicBool,
    waveform: Mutex<Vec<f32>>,

    // Record & playback test buffer (mono f32 samples + capture sample rate)
    test_buffer: Mutex<TestRecordingBuffer>,

    // Shared output producers so both hardware mic and phone mic feed monitoring + virtual mic
    monitor_producer: Mutex<Option<ringbuf::HeapProd<f32>>>,
    virtual_producer: Mutex<Option<ringbuf::HeapProd<f32>>>,

    // Device metadata & status
    meta: Mutex<VoiceMeta>,
}

struct TestRecordingBuffer {
    samples: Vec<f32>,
    sample_rate: u32,
    playback_pos: f64,
}

#[derive(Default, Clone)]
struct VoiceMeta {
    input_device_id: Option<String>,
    input_device_name: Option<String>,
    output_device_id: Option<String>,
    output_device_name: Option<String>,
    virtual_mic_device_id: Option<String>,
    virtual_mic_device_name: Option<String>,
    input_sample_rate: u32,
    output_sample_rate: u32,
    last_error: Option<String>,
}

enum VoiceCmd {
    PreferredInput(Option<String>),
    StartMic {
        device_id: Option<String>,
        reply: Sender<Result<(), AudioError>>,
    },
    StopMic {
        reply: Sender<Result<(), AudioError>>,
    },
    SetMonitoring {
        enabled: bool,
        output_device_id: Option<String>,
        reply: Sender<Result<(), AudioError>>,
    },
    SetVirtualMic {
        enabled: bool,
        device_id: Option<String>,
        reply: Sender<Result<(), AudioError>>,
    },
    ResyncOutputsForPhone {
        sample_rate: u32,
    },
    SetOutputDevice {
        device_id: Option<String>,
        reply: Sender<Result<(), AudioError>>,
    },
    StartTestRecord {
        reply: Sender<Result<(), AudioError>>,
    },
    StopTestRecord {
        reply: Sender<Result<(), AudioError>>,
    },
    PlayTestRecording {
        output_device_id: Option<String>,
        reply: Sender<Result<(), AudioError>>,
    },
    StopTestPlayback {
        reply: Sender<Result<(), AudioError>>,
    },
}

pub struct VoiceEngine {
    shared: Arc<SharedVoiceState>,
    tx: Sender<VoiceCmd>,
}

impl VoiceEngine {
    pub fn new(mic_volume: f32, output_volume: f32) -> Self {
        let shared = Arc::new(SharedVoiceState {
            mic_active: AtomicBool::new(false),
            mic_muted: AtomicBool::new(false),
            monitoring: AtomicBool::new(false),
            virtual_mic_enabled: AtomicBool::new(false),
            phone_mic_mode: AtomicBool::new(false),
            last_phone_audio: Mutex::new(None),
            phone_sample_rate: AtomicU32::new(48_000),
            test_recording: AtomicBool::new(false),
            test_playing: AtomicBool::new(false),
            mic_volume: AtomicF32::new(mic_volume.clamp(0.0, 2.0)),
            output_volume: AtomicF32::new(output_volume.clamp(0.0, 2.0)),
            input_rms: AtomicF32::new(0.0),
            output_rms: AtomicF32::new(0.0),
            clipping: AtomicBool::new(false),
            waveform: Mutex::new(vec![0.0; WAVEFORM_POINTS]),
            test_buffer: Mutex::new(TestRecordingBuffer {
                samples: Vec::new(),
                sample_rate: 48_000,
                playback_pos: 0.0,
            }),
            monitor_producer: Mutex::new(None),
            virtual_producer: Mutex::new(None),
            meta: Mutex::new(VoiceMeta::default()),
        });

        let (tx, rx) = mpsc::channel::<VoiceCmd>();
        let worker_shared = Arc::clone(&shared);

        thread::Builder::new()
            .name("phosphorous-voice-audio".to_string())
            .spawn(move || voice_worker_loop(worker_shared, rx))
            .expect("Failed to spawn voice audio thread");

        Self { shared, tx }
    }

    pub fn prefer_input(&self, id: Option<String>) {
        let _ = self.tx.send(VoiceCmd::PreferredInput(id));
    }

    pub fn start_mic(&self, device_id: Option<String>) -> Result<(), AudioError> {
        let (reply, rx) = mpsc::channel();
        self.tx
            .send(VoiceCmd::StartMic { device_id, reply })
            .map_err(|_| AudioError::StreamError("Voice thread unavailable".into()))?;
        rx.recv()
            .map_err(|_| AudioError::StreamError("Voice thread disconnected".into()))?
    }

    pub fn stop_mic(&self) -> Result<(), AudioError> {
        let (reply, rx) = mpsc::channel();
        self.tx
            .send(VoiceCmd::StopMic { reply })
            .map_err(|_| AudioError::StreamError("Voice thread unavailable".into()))?;
        rx.recv()
            .map_err(|_| AudioError::StreamError("Voice thread disconnected".into()))?
    }

    pub fn set_monitoring(
        &self,
        enabled: bool,
        output_device_id: Option<String>,
    ) -> Result<(), AudioError> {
        let (reply, rx) = mpsc::channel();
        self.tx
            .send(VoiceCmd::SetMonitoring {
                enabled,
                output_device_id,
                reply,
            })
            .map_err(|_| AudioError::StreamError("Voice thread unavailable".into()))?;
        rx.recv()
            .map_err(|_| AudioError::StreamError("Voice thread disconnected".into()))?
    }

    pub fn set_virtual_mic(
        &self,
        enabled: bool,
        device_id: Option<String>,
    ) -> Result<(), AudioError> {
        let (reply, rx) = mpsc::channel();
        self.tx
            .send(VoiceCmd::SetVirtualMic {
                enabled,
                device_id,
                reply,
            })
            .map_err(|_| AudioError::StreamError("Voice thread unavailable".into()))?;
        rx.recv()
            .map_err(|_| AudioError::StreamError("Voice thread disconnected".into()))?
    }

    pub fn set_output_device(&self, device_id: Option<String>) -> Result<(), AudioError> {
        let (reply, rx) = mpsc::channel();
        self.tx
            .send(VoiceCmd::SetOutputDevice { device_id, reply })
            .map_err(|_| AudioError::StreamError("Voice thread unavailable".into()))?;
        rx.recv()
            .map_err(|_| AudioError::StreamError("Voice thread disconnected".into()))?
    }

    pub fn start_test_recording(&self) -> Result<(), AudioError> {
        let (reply, rx) = mpsc::channel();
        self.tx
            .send(VoiceCmd::StartTestRecord { reply })
            .map_err(|_| AudioError::StreamError("Voice thread unavailable".into()))?;
        rx.recv()
            .map_err(|_| AudioError::StreamError("Voice thread disconnected".into()))?
    }

    pub fn stop_test_recording(&self) -> Result<(), AudioError> {
        let (reply, rx) = mpsc::channel();
        self.tx
            .send(VoiceCmd::StopTestRecord { reply })
            .map_err(|_| AudioError::StreamError("Voice thread unavailable".into()))?;
        rx.recv()
            .map_err(|_| AudioError::StreamError("Voice thread disconnected".into()))?
    }

    pub fn play_test_recording(&self, output_device_id: Option<String>) -> Result<(), AudioError> {
        let (reply, rx) = mpsc::channel();
        self.tx
            .send(VoiceCmd::PlayTestRecording {
                output_device_id,
                reply,
            })
            .map_err(|_| AudioError::StreamError("Voice thread unavailable".into()))?;
        rx.recv()
            .map_err(|_| AudioError::StreamError("Voice thread disconnected".into()))?
    }

    pub fn stop_test_playback(&self) -> Result<(), AudioError> {
        let (reply, rx) = mpsc::channel();
        self.tx
            .send(VoiceCmd::StopTestPlayback { reply })
            .map_err(|_| AudioError::StreamError("Voice thread unavailable".into()))?;
        rx.recv()
            .map_err(|_| AudioError::StreamError("Voice thread disconnected".into()))?
    }

    pub fn set_mic_volume(&self, volume: f32) {
        self.shared.mic_volume.store(volume.clamp(0.0, 2.0));
    }

    pub fn set_output_volume(&self, volume: f32) {
        self.shared.output_volume.store(volume.clamp(0.0, 2.0));
    }

    pub fn set_mic_muted(&self, muted: bool) {
        self.shared.mic_muted.store(muted, Ordering::Relaxed);
    }

    pub fn is_phone_mic_mode(&self) -> bool {
        self.shared.phone_mic_mode.load(Ordering::Relaxed)
    }

    pub fn set_phone_mic_mode(&self, active: bool) {
        // Gate the PC callback immediately. The audio worker releases the stream.
        let previous = self.shared.phone_mic_mode.swap(active, Ordering::Relaxed);
        if active != previous {
            self.clear_phone_audio();
        }
        if active && !previous {
            self.shared.meta.lock().last_error = None;
            let rate = self.shared.phone_sample_rate.load(Ordering::Relaxed);
            let _ = self.tx.send(VoiceCmd::ResyncOutputsForPhone { sample_rate: rate });
        } else if !active && previous {
            let rate = self.shared.meta.lock().input_sample_rate;
            let _ = self.tx.send(VoiceCmd::ResyncOutputsForPhone { sample_rate: rate });
            self.shared.input_rms.store(0.0);
            self.shared.output_rms.store(0.0);
        }
    }

    pub fn set_phone_sample_rate(&self, sample_rate: u32) {
        let clamped = sample_rate.clamp(8_000, 96_000);
        let previous = self.shared.phone_sample_rate.swap(clamped, Ordering::Relaxed);
        if previous == clamped || !self.is_phone_mic_mode() {
            return;
        }
        let _ = self
            .tx
            .send(VoiceCmd::ResyncOutputsForPhone { sample_rate: clamped });
    }

    pub fn ingest_phone_pcm(&self, mono: &[f32], sample_rate: u32) {
        if !self.shared.phone_mic_mode.load(Ordering::Relaxed) {
            return;
        }
        if mono.is_empty() {
            return;
        }
        *self.shared.last_phone_audio.lock() = Some(std::time::Instant::now());
        process_audio_block(&self.shared, mono, sample_rate as usize);
    }

    pub fn clear_phone_audio(&self) {
        *self.shared.last_phone_audio.lock() = None;
        if self.is_phone_mic_mode() {
            self.shared.input_rms.store(0.0);
            self.shared.output_rms.store(0.0);
        }
    }

    fn capture_active(&self) -> bool {
        if self.is_phone_mic_mode() {
            self.shared.last_phone_audio.lock()
                .is_some_and(|last| last.elapsed() < std::time::Duration::from_secs(1))
        } else {
            self.shared.mic_active.load(Ordering::Relaxed)
        }
    }

    pub fn status(&self) -> VoiceStatus {
        let meta = self.shared.meta.lock().clone();
        let (has_rec, rec_secs) = {
            let tb = self.shared.test_buffer.lock();
            let secs = tb.samples.len() as f32 / tb.sample_rate.max(1) as f32;
            (!tb.samples.is_empty(), secs)
        };

        VoiceStatus {
            mic_active: self.capture_active(),
            mic_muted: self.shared.mic_muted.load(Ordering::Relaxed),
            monitoring: self.shared.monitoring.load(Ordering::Relaxed),
            virtual_mic_enabled: self.shared.virtual_mic_enabled.load(Ordering::Relaxed),
            voice_source: if self.shared.phone_mic_mode.load(Ordering::Relaxed) {
                "phone".to_string()
            } else {
                "hardware".to_string()
            },
            test_recording: self.shared.test_recording.load(Ordering::Relaxed),
            test_playing: self.shared.test_playing.load(Ordering::Relaxed),
            has_test_recording: has_rec,
            test_recording_secs: rec_secs,
            mic_volume: self.shared.mic_volume.load(),
            output_volume: self.shared.output_volume.load(),
            input_device_id: meta.input_device_id,
            input_device_name: meta.input_device_name,
            output_device_id: meta.output_device_id,
            output_device_name: meta.output_device_name,
            virtual_mic_device_id: meta.virtual_mic_device_id,
            virtual_mic_device_name: meta.virtual_mic_device_name,
            input_sample_rate: if self.is_phone_mic_mode() {
                self.shared.phone_sample_rate.load(Ordering::Relaxed)
            } else {
                meta.input_sample_rate
            },
            output_sample_rate: meta.output_sample_rate,
            last_error: meta.last_error,
        }
    }

    pub fn telemetry(&self) -> VoiceTelemetrySnapshot {
        let mic_active = self.capture_active();
        let mic_muted = self.shared.mic_muted.load(Ordering::Relaxed);
        let monitoring = self.shared.monitoring.load(Ordering::Relaxed);
        let virtual_mic_enabled = self.shared.virtual_mic_enabled.load(Ordering::Relaxed);
        let test_recording = self.shared.test_recording.load(Ordering::Relaxed);
        let test_playing = self.shared.test_playing.load(Ordering::Relaxed);

        let (has_rec, rec_secs) = {
            let tb = self.shared.test_buffer.lock();
            let secs = tb.samples.len() as f32 / tb.sample_rate.max(1) as f32;
            (!tb.samples.is_empty(), secs)
        };

        let raw_in = if mic_active {
            self.shared.input_rms.load()
        } else {
            0.0
        };
        let raw_out = if mic_active || test_playing {
            self.shared.output_rms.load()
        } else {
            0.0
        };

        let input_db = rms_to_db(raw_in);
        let output_db = rms_to_db(raw_out);
        let input_level = db_to_visual(input_db);
        let output_level = db_to_visual(output_db);

        let clipping = self.shared.clipping.swap(false, Ordering::Relaxed);
        let waveform = if mic_active && !mic_muted {
            self.shared.waveform.lock().clone()
        } else {
            vec![0.0; WAVEFORM_POINTS]
        };

        VoiceTelemetrySnapshot {
            mic_active,
            mic_muted,
            monitoring,
            virtual_mic_enabled,
            test_recording,
            test_playing,
            has_test_recording: has_rec,
            test_recording_secs: rec_secs,
            input_level,
            output_level,
            input_db,
            output_db,
            clipping,
            waveform,
        }
    }
}

fn rms_to_db(rms: f32) -> f32 {
    if rms <= 0.0001 {
        -60.0
    } else {
        (20.0 * rms.log10()).clamp(-60.0, 0.0)
    }
}

fn db_to_visual(db: f32) -> f32 {
    ((db + 60.0) / 60.0).clamp(0.0, 1.0)
}

#[allow(unused_assignments, unused_variables)]
fn voice_worker_loop(shared: Arc<SharedVoiceState>, rx: mpsc::Receiver<VoiceCmd>) {
    let mut input_stream: Option<Stream> = None;
    let mut monitor_stream: Option<Stream> = None;
    let mut virtual_stream: Option<Stream> = None;
    let mut test_playback_stream: Option<Stream> = None;
    let mut current_input_id: Option<String> = None;
    let mut current_output_id: Option<String> = None;
    let mut current_virtual_id: Option<String> = None;

    // Seed initial output device metadata if available
    if let Ok((_, out_info)) = resolve_output_device(None) {
        let mut meta = shared.meta.lock();
        meta.output_device_id = Some(out_info.id.clone());
        meta.output_device_name = Some(out_info.name);
        meta.output_sample_rate = out_info.sample_rate;
        current_output_id = Some(out_info.id);
    }

    while let Ok(cmd) = rx.recv() {
        match cmd {
            VoiceCmd::PreferredInput(id) => current_input_id = id,
            VoiceCmd::StartMic { device_id, reply } => {
                // Tear down existing input stream first
                input_stream = None;
                shared.mic_active.store(false, Ordering::Relaxed);

                let target_id = device_id.or_else(|| current_input_id.clone());
                let result = open_input_stream(target_id.as_deref(), Arc::clone(&shared));

                match result {
                    Ok((stream, info)) => {
                        input_stream = Some(stream);
                        current_input_id = Some(info.id.clone());
                        shared.mic_active.store(true, Ordering::Relaxed);
                        {
                            let mut meta = shared.meta.lock();
                            meta.input_device_id = Some(info.id);
                            meta.input_device_name = Some(info.name);
                            meta.input_sample_rate = info.sample_rate;
                            meta.last_error = None;
                        }
                        // If monitoring was already enabled, re-sync monitor stream rate
                        if shared.monitoring.load(Ordering::Relaxed) {
                            monitor_stream = None;
                            *shared.monitor_producer.lock() = None;
                            let in_rate = shared.meta.lock().input_sample_rate.max(8_000);
                            if let Ok((m_stream, m_prod, out_info)) = open_monitor_stream(
                                current_output_id.as_deref(),
                                in_rate,
                                Arc::clone(&shared),
                            ) {
                                *shared.monitor_producer.lock() = Some(m_prod);
                                monitor_stream = Some(m_stream);
                                let mut meta = shared.meta.lock();
                                meta.output_device_id = Some(out_info.id);
                                meta.output_device_name = Some(out_info.name);
                                meta.output_sample_rate = out_info.sample_rate;
                            }
                        }
                        // Re-sync virtual mic stream rate if enabled
                        if shared.virtual_mic_enabled.load(Ordering::Relaxed) {
                            virtual_stream = None;
                            *shared.virtual_producer.lock() = None;
                            if let Some(ref vid) = current_virtual_id {
                                let in_rate = shared.meta.lock().input_sample_rate.max(8_000);
                                if let Ok((v_stream, v_prod, v_info)) = open_virtual_stream(
                                    Some(vid.as_str()),
                                    in_rate,
                                    Arc::clone(&shared),
                                ) {
                                    *shared.virtual_producer.lock() = Some(v_prod);
                                    virtual_stream = Some(v_stream);
                                    let mut meta = shared.meta.lock();
                                    meta.virtual_mic_device_id = Some(v_info.id);
                                    meta.virtual_mic_device_name = Some(v_info.name);
                                }
                            }
                        }
                        let _ = reply.send(Ok(()));
                    }
                    Err(e) => {
                        shared.meta.lock().last_error = Some(e.to_string());
                        let _ = reply.send(Err(e));
                    }
                }
            }

            VoiceCmd::StopMic { reply } => {
                input_stream = None;
                {
                    let mut meta = shared.meta.lock();
                    meta.input_device_id = None;
                    meta.input_device_name = None;
                }
                monitor_stream = None;
                virtual_stream = None;
                *shared.monitor_producer.lock() = None;
                *shared.virtual_producer.lock() = None;
                shared.mic_active.store(false, Ordering::Relaxed);
                shared.monitoring.store(false, Ordering::Relaxed);
                shared.virtual_mic_enabled.store(false, Ordering::Relaxed);
                shared.test_recording.store(false, Ordering::Relaxed);
                shared.input_rms.store(0.0);
                shared.output_rms.store(0.0);
                let _ = reply.send(Ok(()));
            }

            VoiceCmd::SetMonitoring {
                enabled,
                output_device_id,
                reply,
            } => {
                if let Some(id) = output_device_id {
                    current_output_id = Some(id);
                }

                if !enabled {
                    monitor_stream = None;
                    *shared.monitor_producer.lock() = None;
                    shared.monitoring.store(false, Ordering::Relaxed);
                    let _ = reply.send(Ok(()));
                    continue;
                }

                // Stop any test playback to avoid doubling
                test_playback_stream = None;
                shared.test_playing.store(false, Ordering::Relaxed);

                // Ensure microphone is active before enabling live monitoring (unless phone mic is active)
                if input_stream.is_none() && !shared.phone_mic_mode.load(Ordering::Relaxed) {
                    match open_input_stream(current_input_id.as_deref(), Arc::clone(&shared)) {
                        Ok((stream, info)) => {
                            input_stream = Some(stream);
                            current_input_id = Some(info.id.clone());
                            shared.mic_active.store(true, Ordering::Relaxed);
                            let mut meta = shared.meta.lock();
                            meta.input_device_id = Some(info.id);
                            meta.input_device_name = Some(info.name);
                            meta.input_sample_rate = info.sample_rate;
                            meta.last_error = None;
                        }
                        Err(e) => {
                            shared.meta.lock().last_error = Some(e.to_string());
                            let _ = reply.send(Err(e));
                            continue;
                        }
                    }
                }

                let in_rate = if shared.phone_mic_mode.load(Ordering::Relaxed) {
                    shared.phone_sample_rate.load(Ordering::Relaxed).max(8_000)
                } else {
                    shared.meta.lock().input_sample_rate.max(8_000)
                };
                monitor_stream = None;
                *shared.monitor_producer.lock() = None;

                match open_monitor_stream(
                    current_output_id.as_deref(),
                    in_rate,
                    Arc::clone(&shared),
                ) {
                    Ok((m_stream, m_prod, out_info)) => {
                        *shared.monitor_producer.lock() = Some(m_prod);
                        monitor_stream = Some(m_stream);
                        shared.monitoring.store(true, Ordering::Relaxed);
                        let mut meta = shared.meta.lock();
                        meta.output_device_id = Some(out_info.id);
                        meta.output_device_name = Some(out_info.name);
                        meta.output_sample_rate = out_info.sample_rate;
                        meta.last_error = None;
                        let _ = reply.send(Ok(()));
                    }
                    Err(e) => {
                        shared.monitoring.store(false, Ordering::Relaxed);
                        shared.meta.lock().last_error = Some(e.to_string());
                        let _ = reply.send(Err(e));
                    }
                }
            }

            VoiceCmd::SetVirtualMic {
                enabled,
                device_id,
                reply,
            } => {
                if let Some(id) = device_id {
                    current_virtual_id = if id.is_empty() { None } else { Some(id) };
                }

                if let Some(ref vid) = current_virtual_id {
                    if let Ok((_, info)) = super::devices::resolve_virtual_output(Some(vid.as_str())) {
                        let mut meta = shared.meta.lock();
                        meta.virtual_mic_device_id = Some(info.id);
                        meta.virtual_mic_device_name = Some(info.name);
                    }
                } else {
                    let mut meta = shared.meta.lock();
                    meta.virtual_mic_device_id = None;
                    meta.virtual_mic_device_name = None;
                }

                if !enabled {
                    virtual_stream = None;
                    *shared.virtual_producer.lock() = None;
                    shared.virtual_mic_enabled.store(false, Ordering::Relaxed);
                    let _ = reply.send(Ok(()));
                    continue;
                }

                let Some(ref vid) = current_virtual_id else {
                    shared.virtual_mic_enabled.store(false, Ordering::Relaxed);
                    let _ = reply.send(Err(AudioError::DeviceNotFound(
                        "Select a virtual cable output (e.g. CABLE Input) first.".into(),
                    )));
                    continue;
                };

                // Enabling clip routing in standby must not implicitly open the mic.
                // StartMic and phone connection resync this stream at the source rate.
                let in_rate = if shared.phone_mic_mode.load(Ordering::Relaxed) {
                    shared.phone_sample_rate.load(Ordering::Relaxed).max(8_000)
                } else {
                    shared.meta.lock().input_sample_rate.max(8_000)
                };
                virtual_stream = None;
                *shared.virtual_producer.lock() = None;

                match open_virtual_stream(Some(vid.as_str()), in_rate, Arc::clone(&shared)) {
                    Ok((v_stream, v_prod, v_info)) => {
                        *shared.virtual_producer.lock() = Some(v_prod);
                        virtual_stream = Some(v_stream);
                        shared.virtual_mic_enabled.store(true, Ordering::Relaxed);
                        let mut meta = shared.meta.lock();
                        meta.virtual_mic_device_id = Some(v_info.id);
                        meta.virtual_mic_device_name = Some(v_info.name);
                        meta.last_error = None;
                        let _ = reply.send(Ok(()));
                    }
                    Err(e) => {
                        shared.virtual_mic_enabled.store(false, Ordering::Relaxed);
                        shared.meta.lock().last_error = Some(e.to_string());
                        let _ = reply.send(Err(e));
                    }
                }
            }

            VoiceCmd::ResyncOutputsForPhone { sample_rate } => {
                if shared.phone_mic_mode.load(Ordering::Relaxed) {
                    input_stream = None;
                    shared.mic_active.store(false, Ordering::Relaxed);
                }
                let in_rate = sample_rate.max(8_000);
                if shared.monitoring.load(Ordering::Relaxed) {
                    monitor_stream = None;
                    *shared.monitor_producer.lock() = None;
                    if let Ok((m_stream, m_prod, _)) = open_monitor_stream(
                        current_output_id.as_deref(),
                        in_rate,
                        Arc::clone(&shared),
                    ) {
                        *shared.monitor_producer.lock() = Some(m_prod);
                        monitor_stream = Some(m_stream);
                    }
                }
                if shared.virtual_mic_enabled.load(Ordering::Relaxed) {
                    if let Some(ref vid) = current_virtual_id {
                        virtual_stream = None;
                        *shared.virtual_producer.lock() = None;
                        if let Ok((v_stream, v_prod, _)) = open_virtual_stream(
                            Some(vid.as_str()),
                            in_rate,
                            Arc::clone(&shared),
                        ) {
                            *shared.virtual_producer.lock() = Some(v_prod);
                            virtual_stream = Some(v_stream);
                        }
                    }
                }
            }

            VoiceCmd::SetOutputDevice { device_id, reply } => {
                current_output_id = device_id.clone();
                match resolve_output_device(device_id.as_deref()) {
                    Ok((_, out_info)) => {
                        {
                            let mut meta = shared.meta.lock();
                            meta.output_device_id = Some(out_info.id.clone());
                            meta.output_device_name = Some(out_info.name);
                            meta.output_sample_rate = out_info.sample_rate;
                        }
                        if shared.monitoring.load(Ordering::Relaxed) {
                            let in_rate = if shared.phone_mic_mode.load(Ordering::Relaxed) {
                                shared.phone_sample_rate.load(Ordering::Relaxed)
                            } else {
                                shared.meta.lock().input_sample_rate.max(8_000)
                            };
                            monitor_stream = None;
                            *shared.monitor_producer.lock() = None;
                            if let Ok((m_stream, m_prod, _)) = open_monitor_stream(
                                Some(&out_info.id),
                                in_rate,
                                Arc::clone(&shared),
                            ) {
                                *shared.monitor_producer.lock() = Some(m_prod);
                                monitor_stream = Some(m_stream);
                            }
                        }
                        let _ = reply.send(Ok(()));
                    }
                    Err(e) => {
                        let _ = reply.send(Err(e));
                    }
                }
            }

            VoiceCmd::StartTestRecord { reply } => {
                monitor_stream = None;
                *shared.monitor_producer.lock() = None;
                shared.monitoring.store(false, Ordering::Relaxed);
                test_playback_stream = None;
                shared.test_playing.store(false, Ordering::Relaxed);

                if input_stream.is_none() && !shared.phone_mic_mode.load(Ordering::Relaxed) {
                    match open_input_stream(current_input_id.as_deref(), Arc::clone(&shared)) {
                        Ok((stream, info)) => {
                            input_stream = Some(stream);
                            current_input_id = Some(info.id.clone());
                            shared.mic_active.store(true, Ordering::Relaxed);
                            let mut meta = shared.meta.lock();
                            meta.input_device_id = Some(info.id);
                            meta.input_device_name = Some(info.name);
                            meta.input_sample_rate = info.sample_rate;
                            meta.last_error = None;
                        }
                        Err(e) => {
                            let _ = reply.send(Err(e));
                            continue;
                        }
                    }
                }

                let in_rate = if shared.phone_mic_mode.load(Ordering::Relaxed) {
                    shared.phone_sample_rate.load(Ordering::Relaxed).max(8_000)
                } else {
                    shared.meta.lock().input_sample_rate.max(8_000)
                };
                {
                    let mut tb = shared.test_buffer.lock();
                    tb.samples.clear();
                    tb.sample_rate = in_rate;
                    tb.playback_pos = 0.0;
                }
                shared.test_recording.store(true, Ordering::Relaxed);
                let _ = reply.send(Ok(()));
            }

            VoiceCmd::StopTestRecord { reply } => {
                shared.test_recording.store(false, Ordering::Relaxed);
                let _ = reply.send(Ok(()));
            }

            VoiceCmd::PlayTestRecording {
                output_device_id,
                reply,
            } => {
                if let Some(id) = output_device_id {
                    current_output_id = Some(id);
                }
                shared.test_recording.store(false, Ordering::Relaxed);
                monitor_stream = None;
                *shared.monitor_producer.lock() = None;
                shared.monitoring.store(false, Ordering::Relaxed);
                test_playback_stream = None;

                let has_audio = !shared.test_buffer.lock().samples.is_empty();
                if !has_audio {
                    let _ = reply.send(Err(AudioError::StreamError(
                        "No test recording available yet. Record a short voice sample first."
                            .into(),
                    )));
                    continue;
                }

                {
                    shared.test_buffer.lock().playback_pos = 0.0;
                }

                match open_test_playback_stream(
                    current_output_id.as_deref(),
                    Arc::clone(&shared),
                ) {
                    Ok(stream) => {
                        test_playback_stream = Some(stream);
                        shared.test_playing.store(true, Ordering::Relaxed);
                        let _ = reply.send(Ok(()));
                    }
                    Err(e) => {
                        shared.test_playing.store(false, Ordering::Relaxed);
                        let _ = reply.send(Err(e));
                    }
                }
            }

            VoiceCmd::StopTestPlayback { reply } => {
                test_playback_stream = None;
                shared.test_playing.store(false, Ordering::Relaxed);
                let _ = reply.send(Ok(()));
            }
        }
    }
}

fn process_audio_block(shared: &SharedVoiceState, mono: &[f32], sample_rate: usize) {
    if mono.is_empty() {
        return;
    }
    let muted = shared.mic_muted.load(Ordering::Relaxed);
    let mic_vol = if muted {
        0.0
    } else {
        shared.mic_volume.load()
    };
    let out_vol = shared.output_volume.load();

    let mut sum_in_sq = 0.0f32;
    let mut sum_out_sq = 0.0f32;
    let mut clipped = false;

    let is_monitoring = shared.monitoring.load(Ordering::Relaxed);
    let is_virtual = shared.virtual_mic_enabled.load(Ordering::Relaxed);
    let is_recording = shared.test_recording.load(Ordering::Relaxed);

    let mut prod_guard = if is_monitoring {
        shared.monitor_producer.try_lock()
    } else {
        None
    };

    let mut virt_guard = if is_virtual {
        shared.virtual_producer.try_lock()
    } else {
        None
    };

    let mut rec_guard = if is_recording {
        shared.test_buffer.try_lock()
    } else {
        None
    };

    let max_rec_samples = sample_rate * MAX_TEST_RECORD_SECS;

    for &raw in mono {
        let after_mic = (raw * mic_vol).clamp(-1.5, 1.5);
        // Monitor gain belongs only to local listening. The cable and the
        // recorded test both use the post-mute, post-mic-gain signal.
        let send = after_mic.clamp(-1.0, 1.0);
        let monitor = (after_mic * out_vol).clamp(-1.0, 1.0);

        if after_mic.abs() >= 0.98 || (is_monitoring && monitor.abs() >= 0.98) {
            clipped = true;
        }

        sum_in_sq += after_mic * after_mic;
        sum_out_sq += monitor * monitor;

        if let Some(ref mut prod_opt) = prod_guard {
            if let Some(ref mut prod) = prod_opt.as_mut() {
                let _ = prod.try_push(monitor);
            }
        }

        if let Some(ref mut virt_opt) = virt_guard {
            if let Some(ref mut prod) = virt_opt.as_mut() {
                let _ = prod.try_push(send);
            }
        }

        if let Some(ref mut tb) = rec_guard {
            if tb.samples.len() < max_rec_samples {
                tb.samples.push(send);
            } else {
                shared.test_recording.store(false, Ordering::Relaxed);
            }
        }
    }

    let n = mono.len() as f32;
    let in_rms = (sum_in_sq / n).sqrt();
    let out_rms = (sum_out_sq / n).sqrt();

    let prev_in = shared.input_rms.load();
    let prev_out = shared.output_rms.load();
    let smooth_in = if in_rms > prev_in {
        in_rms
    } else {
        prev_in * 0.72 + in_rms * 0.28
    };
    let smooth_out = if out_rms > prev_out {
        out_rms
    } else {
        prev_out * 0.72 + out_rms * 0.28
    };

    shared.input_rms.store(smooth_in);
    shared.output_rms.store(smooth_out);
    if clipped {
        shared.clipping.store(true, Ordering::Relaxed);
    }

    if let Some(mut wf) = shared.waveform.try_lock() {
        let step = (mono.len() / WAVEFORM_POINTS).max(1);
        for i in 0..WAVEFORM_POINTS {
            let idx = (i * step).min(mono.len() - 1);
            wf[i] = (mono[idx] * mic_vol).clamp(-1.0, 1.0);
        }
    }
}

fn open_input_stream(
    device_id: Option<&str>,
    shared: Arc<SharedVoiceState>,
) -> Result<(Stream, super::AudioDeviceInfo), AudioError> {
    let (device, info) = resolve_input_device(device_id)?;
    let supported = device
        .default_input_config()
        .map_err(|e| AudioError::StreamError(format!("Failed to read input config: {e}")))?;

    let sample_format = supported.sample_format();
    let config: StreamConfig = supported.into();
    let channels = config.channels.max(1) as usize;
    let sample_rate = config.sample_rate.0 as usize;

    let shared_err = Arc::clone(&shared);
    let err_fn = move |err: cpal::StreamError| {
        shared_err.meta.lock().last_error = Some(format!("Mic stream error: {err}"));
    };

    let process_mono_frames = move |mono: &[f32]| {
        // Yield cleanly to connected phone mic so audio does not double up
        if shared.phone_mic_mode.load(Ordering::Relaxed) {
            return;
        }
        process_audio_block(&shared, mono, sample_rate);
    };

    let stream = match sample_format {
        SampleFormat::F32 => {
            let mut mono_buf = Vec::with_capacity(2048);
            device.build_input_stream(
                &config,
                move |data: &[f32], _| {
                    mono_buf.clear();
                    for frame in data.chunks(channels) {
                        let avg = frame.iter().copied().sum::<f32>() / frame.len().max(1) as f32;
                        mono_buf.push(avg);
                    }
                    process_mono_frames(&mono_buf);
                },
                err_fn,
                None,
            )
        }
        SampleFormat::I16 => {
            let mut mono_buf = Vec::with_capacity(2048);
            device.build_input_stream(
                &config,
                move |data: &[i16], _| {
                    mono_buf.clear();
                    for frame in data.chunks(channels) {
                        let avg = frame
                            .iter()
                            .map(|&s| s.to_sample::<f32>())
                            .sum::<f32>()
                            / frame.len().max(1) as f32;
                        mono_buf.push(avg);
                    }
                    process_mono_frames(&mono_buf);
                },
                err_fn,
                None,
            )
        }
        SampleFormat::U16 => {
            let mut mono_buf = Vec::with_capacity(2048);
            device.build_input_stream(
                &config,
                move |data: &[u16], _| {
                    mono_buf.clear();
                    for frame in data.chunks(channels) {
                        let avg = frame
                            .iter()
                            .map(|&s| s.to_sample::<f32>())
                            .sum::<f32>()
                            / frame.len().max(1) as f32;
                        mono_buf.push(avg);
                    }
                    process_mono_frames(&mono_buf);
                },
                err_fn,
                None,
            )
        }
        other => {
            return Err(AudioError::StreamError(format!(
                "Unsupported microphone sample format: {other:?}"
            )));
        }
    }
    .map_err(|e| AudioError::StreamError(format!("Could not open microphone stream: {e}")))?;

    stream
        .play()
        .map_err(|e| AudioError::StreamError(format!("Could not start microphone stream: {e}")))?;

    Ok((stream, info))
}

fn open_virtual_stream(
    device_id: Option<&str>,
    input_rate: u32,
    shared: Arc<SharedVoiceState>,
) -> Result<(Stream, ringbuf::HeapProd<f32>, super::AudioDeviceInfo), AudioError> {
    let result = open_voice_stream(device_id, input_rate, Arc::clone(&shared), true);
    if let Err(err) = &result {
        shared.virtual_mic_enabled.store(false, Ordering::Relaxed);
        shared.meta.lock().last_error = Some(format!("Virtual mic: {err}"));
    }
    result
}

fn open_monitor_stream(
    device_id: Option<&str>,
    input_rate: u32,
    shared: Arc<SharedVoiceState>,
) -> Result<(Stream, ringbuf::HeapProd<f32>, super::AudioDeviceInfo), AudioError> {
    open_voice_stream(device_id, input_rate, shared, false)
}

fn open_voice_stream(
    output_device_id: Option<&str>,
    input_sample_rate: u32,
    shared: Arc<SharedVoiceState>,
    virtual_send: bool,
) -> Result<(Stream, ringbuf::HeapProd<f32>, super::AudioDeviceInfo), AudioError> {
    let (device, info) = if virtual_send {
        super::devices::resolve_virtual_output(output_device_id)?
    } else {
        resolve_output_device(output_device_id)?
    };
    let supported = device
        .default_output_config()
        .map_err(|e| AudioError::StreamError(format!("Failed to read output config: {e}")))?;

    let sample_format = supported.sample_format();
    let config: StreamConfig = supported.into();
    let channels = config.channels.max(1) as usize;
    let out_rate = config.sample_rate.0.max(8_000);

    // ~180ms ring buffer to keep monitoring responsive while absorbing Windows WASAPI jitter
    let rb = HeapRb::<f32>::new((input_sample_rate as usize / 5).max(4096));
    let (prod, mut cons) = rb.split();

    let ratio = input_sample_rate as f64 / out_rate as f64;
    let mut frac = 0.0f64;
    let mut prev_s = 0.0f32;
    let mut curr_s = 0.0f32;

    let mut next_sample = move || -> f32 {
        frac += ratio;
        while frac >= 1.0 {
            prev_s = curr_s;
            curr_s = cons.try_pop().unwrap_or(0.0);
            frac -= 1.0;
        }
        let t = frac as f32;
        (prev_s + (curr_s - prev_s) * t).clamp(-1.0, 1.0)
    };

    let shared_err = Arc::clone(&shared);
    let err_fn = move |err: cpal::StreamError| {
        let route = if virtual_send {
            shared_err.virtual_mic_enabled.store(false, Ordering::Relaxed);
            "Virtual mic"
        } else {
            shared_err.monitoring.store(false, Ordering::Relaxed);
            "Monitor"
        };
        shared_err.meta.lock().last_error = Some(format!("{route} output error: {err}"));
    };

    let stream = match sample_format {
        SampleFormat::F32 => device.build_output_stream(
            &config,
            move |data: &mut [f32], _| {
                for frame in data.chunks_mut(channels) {
                    let s = next_sample();
                    for ch in frame.iter_mut() {
                        *ch = s;
                    }
                }
            },
            err_fn,
            None,
        ),
        SampleFormat::I16 => device.build_output_stream(
            &config,
            move |data: &mut [i16], _| {
                for frame in data.chunks_mut(channels) {
                    let s: i16 = next_sample().to_sample();
                    for ch in frame.iter_mut() {
                        *ch = s;
                    }
                }
            },
            err_fn,
            None,
        ),
        SampleFormat::U16 => device.build_output_stream(
            &config,
            move |data: &mut [u16], _| {
                for frame in data.chunks_mut(channels) {
                    let s: u16 = next_sample().to_sample();
                    for ch in frame.iter_mut() {
                        *ch = s;
                    }
                }
            },
            err_fn,
            None,
        ),
        other => {
            return Err(AudioError::StreamError(format!(
                "Unsupported output sample format: {other:?}"
            )));
        }
    }
    .map_err(|e| AudioError::StreamError(format!("Could not open monitor output: {e}")))?;

    stream
        .play()
        .map_err(|e| AudioError::StreamError(format!("Could not start monitor output: {e}")))?;

    Ok((stream, prod, info))
}

fn open_test_playback_stream(
    output_device_id: Option<&str>,
    shared: Arc<SharedVoiceState>,
) -> Result<Stream, AudioError> {
    let (device, _) = resolve_output_device(output_device_id)?;
    let supported = device
        .default_output_config()
        .map_err(|e| AudioError::StreamError(format!("Failed to read output config: {e}")))?;

    let sample_format = supported.sample_format();
    let config: StreamConfig = supported.into();
    let channels = config.channels.max(1) as usize;
    let out_rate = config.sample_rate.0.max(8_000) as f64;

    let shared_cb = Arc::clone(&shared);
    let fill_mono = move |out_frames: usize, dst: &mut Vec<f32>| {
        dst.clear();
        let out_vol = shared_cb.output_volume.load();
        let mut tb = shared_cb.test_buffer.lock();
        let len = tb.samples.len();
        if len == 0 || !shared_cb.test_playing.load(Ordering::Relaxed) {
            dst.resize(out_frames, 0.0);
            return;
        }
        let step = tb.sample_rate.max(8_000) as f64 / out_rate;
        let mut sum_sq = 0.0f32;
        for _ in 0..out_frames {
            let idx = tb.playback_pos as usize;
            if idx >= len {
                shared_cb.test_playing.store(false, Ordering::Relaxed);
                dst.push(0.0);
                continue;
            }
            let frac = (tb.playback_pos - idx as f64) as f32;
            let s0 = tb.samples[idx];
            let s1 = tb.samples.get(idx + 1).copied().unwrap_or(s0);
            let sample = ((s0 + (s1 - s0) * frac) * out_vol).clamp(-1.0, 1.0);
            sum_sq += sample * sample;
            dst.push(sample);
            tb.playback_pos += step;
        }
        let rms = (sum_sq / out_frames.max(1) as f32).sqrt();
        shared_cb.output_rms.store(rms);
    };

    let err_fn = |err: cpal::StreamError| {
        eprintln!("Test playback stream error: {err}");
    };

    let stream = match sample_format {
        SampleFormat::F32 => {
            let mut tmp = Vec::with_capacity(1024);
            device.build_output_stream(
                &config,
                move |data: &mut [f32], _| {
                    let frames = data.len() / channels;
                    fill_mono(frames, &mut tmp);
                    for (frame, &s) in data.chunks_mut(channels).zip(tmp.iter()) {
                        for ch in frame.iter_mut() {
                            *ch = s;
                        }
                    }
                },
                err_fn,
                None,
            )
        }
        SampleFormat::I16 => {
            let mut tmp = Vec::with_capacity(1024);
            device.build_output_stream(
                &config,
                move |data: &mut [i16], _| {
                    let frames = data.len() / channels;
                    fill_mono(frames, &mut tmp);
                    for (frame, &s) in data.chunks_mut(channels).zip(tmp.iter()) {
                        let sample: i16 = s.to_sample();
                        for ch in frame.iter_mut() {
                            *ch = sample;
                        }
                    }
                },
                err_fn,
                None,
            )
        }
        SampleFormat::U16 => {
            let mut tmp = Vec::with_capacity(1024);
            device.build_output_stream(
                &config,
                move |data: &mut [u16], _| {
                    let frames = data.len() / channels;
                    fill_mono(frames, &mut tmp);
                    for (frame, &s) in data.chunks_mut(channels).zip(tmp.iter()) {
                        let sample: u16 = s.to_sample();
                        for ch in frame.iter_mut() {
                            *ch = sample;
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
    .map_err(|e| AudioError::StreamError(format!("Could not open test playback stream: {e}")))?;

    stream
        .play()
        .map_err(|e| AudioError::StreamError(format!("Could not start test playback stream: {e}")))?;

    Ok(stream)
}

#[cfg(test)]
#[path = "voice_tests.rs"]
mod voice_tests;
