use std::fs::File;
use std::path::Path;

use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{DecoderOptions, CODEC_TYPE_NULL};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

use super::AudioError;

pub const SUPPORTED_EXTENSIONS: &[&str] = &["wav", "mp3", "ogg", "flac", "m4a", "aac"];

#[derive(Debug, Clone)]
pub struct DecodedAudio {
    /// Interleaved stereo (2-channel) normalized f32 PCM samples.
    pub stereo_samples: Vec<f32>,
    pub sample_rate: u32,
    pub original_channels: u16,
    pub duration_secs: f64,
    pub waveform: Vec<f32>,
}

pub fn decode_audio_file(path: &Path) -> Result<DecodedAudio, AudioError> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();

    if !ext.is_empty() && !SUPPORTED_EXTENSIONS.contains(&ext.as_str()) {
        return Err(AudioError::UnsupportedFormat(format!(
            ".{ext} is not supported. Supported formats: WAV, MP3, OGG, FLAC, M4A, AAC."
        )));
    }

    let file = File::open(path)
        .map_err(|e| AudioError::UnsupportedFormat(format!("Unable to open file: {e}")))?;

    let mss = MediaSourceStream::new(Box::new(file), Default::default());

    let mut hint = Hint::new();
    if !ext.is_empty() {
        hint.with_extension(&ext);
    }

    let probed = symphonia::default::get_probe()
        .format(
            &hint,
            mss,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )
        .map_err(|e| {
            AudioError::UnsupportedFormat(format!(
                "Could not recognize audio container ({e}). Ensure the file is a valid WAV, MP3, OGG, FLAC, or M4A/AAC clip."
            ))
        })?;

    let mut format = probed.format;

    let track = format
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
        .ok_or_else(|| AudioError::UnsupportedFormat("No playable audio track found in file.".to_string()))?;

    let track_id = track.id;
    let codec_params = track.codec_params.clone();

    let mut decoder = symphonia::default::get_codecs()
        .make(&codec_params, &DecoderOptions::default())
        .map_err(|e| AudioError::UnsupportedFormat(format!("Unsupported audio codec: {e}")))?;

    let mut sample_rate = codec_params.sample_rate.unwrap_or(48_000);
    let mut original_channels = codec_params
        .channels
        .map(|c| c.count() as u16)
        .unwrap_or(2);

    let mut stereo_samples: Vec<f32> = Vec::new();
    let mut sample_buf: Option<SampleBuffer<f32>> = None;

    loop {
        let packet = match format.next_packet() {
            Ok(packet) => packet,
            Err(SymphoniaError::IoError(err))
                if err.kind() == std::io::ErrorKind::UnexpectedEof =>
            {
                break;
            }
            Err(SymphoniaError::ResetRequired) => {
                decoder.reset();
                continue;
            }
            Err(_) => break,
        };

        if packet.track_id() != track_id {
            continue;
        }

        match decoder.decode(&packet) {
            Ok(decoded) => {
                let spec = *decoded.spec();
                sample_rate = spec.rate;
                let ch = spec.channels.count().max(1);
                original_channels = ch as u16;

                let duration = decoded.capacity() as u64;
                let buf = sample_buf.get_or_insert_with(|| SampleBuffer::<f32>::new(duration, spec));
                if buf.capacity() < decoded.frames() * ch {
                    *buf = SampleBuffer::<f32>::new(duration, spec);
                }

                buf.copy_interleaved_ref(decoded);
                let interleaved = buf.samples();

                if ch == 1 {
                    stereo_samples.reserve(interleaved.len() * 2);
                    for &s in interleaved {
                        stereo_samples.push(s);
                        stereo_samples.push(s);
                    }
                } else if ch == 2 {
                    stereo_samples.extend_from_slice(interleaved);
                } else {
                    // Downmix multi-channel to stereo cleanly
                    let frames = interleaved.len() / ch;
                    stereo_samples.reserve(frames * 2);
                    for frame in interleaved.chunks_exact(ch) {
                        stereo_samples.push(frame[0]);
                        stereo_samples.push(frame[1]);
                    }
                }
            }
            Err(SymphoniaError::DecodeError(_)) => continue,
            Err(SymphoniaError::IoError(_)) => break,
            Err(_) => break,
        }
    }

    if stereo_samples.is_empty() {
        return Err(AudioError::UnsupportedFormat(
            "Audio file decoded to zero samples.".to_string(),
        ));
    }

    let total_frames = stereo_samples.len() / 2;
    let duration_secs = total_frames as f64 / sample_rate.max(1) as f64;
    let waveform = compute_waveform(&stereo_samples, 44);

    Ok(DecodedAudio {
        stereo_samples,
        sample_rate,
        original_channels,
        duration_secs,
        waveform,
    })
}

fn compute_waveform(stereo_samples: &[f32], bars: usize) -> Vec<f32> {
    let total_frames = stereo_samples.len() / 2;
    if total_frames == 0 || bars == 0 {
        return vec![0.12; bars];
    }

    let frames_per_bar = (total_frames / bars).max(1);
    let mut peaks = Vec::with_capacity(bars);
    let mut max_peak: f32 = 0.001;

    for b in 0..bars {
        let start_frame = b * frames_per_bar;
        let end_frame = if b + 1 == bars {
            total_frames
        } else {
            ((b + 1) * frames_per_bar).min(total_frames)
        };

        let mut bar_peak: f32 = 0.0;
        let step = ((end_frame - start_frame) / 256).max(1);
        let mut f = start_frame;
        while f < end_frame {
            let l = stereo_samples[f * 2].abs();
            let r = stereo_samples[f * 2 + 1].abs();
            bar_peak = bar_peak.max(l.max(r));
            f += step;
        }
        max_peak = max_peak.max(bar_peak);
        peaks.push(bar_peak);
    }

    peaks
        .into_iter()
        .map(|p| (p / max_peak).clamp(0.08, 1.0))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::PI;
    use std::io::Write;

    fn write_test_wav(path: &Path, sample_rate: u32, duration_secs: f32) {
        let num_samples = (sample_rate as f32 * duration_secs) as usize;
        let data_bytes = (num_samples * 2) as u32; // 16-bit mono
        let mut f = File::create(path).expect("create temp wav");

        f.write_all(b"RIFF").unwrap();
        f.write_all(&(36 + data_bytes).to_le_bytes()).unwrap();
        f.write_all(b"WAVE").unwrap();
        f.write_all(b"fmt ").unwrap();
        f.write_all(&16u32.to_le_bytes()).unwrap();
        f.write_all(&1u16.to_le_bytes()).unwrap(); // PCM
        f.write_all(&1u16.to_le_bytes()).unwrap(); // mono
        f.write_all(&sample_rate.to_le_bytes()).unwrap();
        f.write_all(&(sample_rate * 2).to_le_bytes()).unwrap();
        f.write_all(&2u16.to_le_bytes()).unwrap();
        f.write_all(&16u16.to_le_bytes()).unwrap();
        f.write_all(b"data").unwrap();
        f.write_all(&data_bytes.to_le_bytes()).unwrap();

        for i in 0..num_samples {
            let t = i as f32 / sample_rate as f32;
            let val = (2.0 * PI * 440.0 * t).sin() * 0.6;
            let s = (val * i16::MAX as f32) as i16;
            f.write_all(&s.to_le_bytes()).unwrap();
        }
    }

    #[test]
    fn decodes_valid_wav_and_generates_waveform() {
        let tmp = std::env::temp_dir().join("phosphorous_test_tone.wav");
        write_test_wav(&tmp, 44_100, 0.5);

        let decoded = decode_audio_file(&tmp).expect("should decode valid wav");
        let _ = std::fs::remove_file(&tmp);

        assert_eq!(decoded.sample_rate, 44_100);
        assert_eq!(decoded.original_channels, 1);
        assert!((decoded.duration_secs - 0.5).abs() < 0.02);
        assert_eq!(decoded.waveform.len(), 44);
        assert!(decoded.waveform.iter().all(|&v| (0.08..=1.0).contains(&v)));
        // Converted to interleaved stereo
        assert_eq!(decoded.stereo_samples.len(), (44_100 / 2) * 2);
    }

    #[test]
    fn rejects_unsupported_format() {
        let tmp = std::env::temp_dir().join("phosphorous_bad.txt");
        std::fs::write(&tmp, b"not audio").unwrap();
        let err = decode_audio_file(&tmp).expect_err("should reject .txt");
        let _ = std::fs::remove_file(&tmp);
        assert!(err.to_string().contains("not supported"));
    }

    #[test]
    fn enumerates_wasapi_audio_host() {
        let list = crate::audio::devices::list_devices();
        assert!(!list.host_name.is_empty());
    }
}
