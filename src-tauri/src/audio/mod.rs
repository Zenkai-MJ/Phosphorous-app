pub mod decoder;
pub mod devices;
pub mod future;
pub mod phone_mic;
pub mod soundboard;
pub mod virtual_mic;
pub mod voice;

use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum AudioError {
    #[error("No audio input device available on this system")]
    NoInputDevice,
    #[error("No audio output device available on this system")]
    NoOutputDevice,
    #[error("Audio device not found: {0}")]
    DeviceNotFound(String),
    #[error("Unsupported or unreadable audio format: {0}")]
    UnsupportedFormat(String),
    #[error("Audio stream error: {0}")]
    StreamError(String),
    #[error("Clip not found: {0}")]
    ClipNotFound(String),
    #[error("Storage error: {0}")]
    StorageError(String),
}

impl From<AudioError> for String {
    fn from(err: AudioError) -> Self {
        err.to_string()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioDeviceInfo {
    pub id: String,
    pub name: String,
    pub kind: String, // "input" | "output"
    pub is_default: bool,
    #[serde(default)]
    pub is_virtual: bool,
    pub sample_rate: u32,
    pub channels: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioDeviceList {
    pub host_name: String,
    pub inputs: Vec<AudioDeviceInfo>,
    pub outputs: Vec<AudioDeviceInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SoundClip {
    pub id: String,
    pub name: String,
    pub file_name: String,
    pub format: String,
    pub duration_secs: f64,
    pub sample_rate: u32,
    pub channels: u16,
    pub volume: f32,
    pub category: String,
    pub accent_color: String,
    pub waveform: Vec<f32>,
    pub file_size_bytes: u64,
    pub created_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivePlaybackInfo {
    pub clip_id: String,
    pub position_secs: f64,
    pub duration_secs: f64,
    pub progress: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceStatus {
    pub mic_active: bool,
    pub mic_muted: bool,
    pub monitoring: bool,
    pub virtual_mic_enabled: bool,
    pub voice_source: String, // "hardware" | "phone"
    pub test_recording: bool,
    pub test_playing: bool,
    pub has_test_recording: bool,
    pub test_recording_secs: f32,
    pub mic_volume: f32,
    pub output_volume: f32,
    pub input_device_id: Option<String>,
    pub input_device_name: Option<String>,
    pub output_device_id: Option<String>,
    pub output_device_name: Option<String>,
    pub virtual_mic_device_id: Option<String>,
    pub virtual_mic_device_name: Option<String>,
    pub input_sample_rate: u32,
    pub output_sample_rate: u32,
    pub last_error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioTelemetry {
    pub mic_active: bool,
    pub mic_muted: bool,
    pub monitoring: bool,
    pub virtual_mic_enabled: bool,
    pub voice_source: String, // "hardware" | "phone"
    pub sending_clips: bool,
    pub phone_muted: bool,
    pub phone_mic_connected: bool,
    pub phone_mic_device: Option<String>,
    pub phone_packets: u64,
    pub test_recording: bool,
    pub test_playing: bool,
    pub has_test_recording: bool,
    pub test_recording_secs: f32,
    pub input_level: f32,     // 0.0..=1.0 visual normalized
    pub output_level: f32,    // 0.0..=1.0 visual normalized
    pub input_db: f32,        // -60.0..=0.0 dBFS
    pub output_db: f32,       // -60.0..=0.0 dBFS
    pub clipping: bool,
    pub waveform: Vec<f32>,   // 48 samples -1.0..=1.0
    pub active_clips: Vec<ActivePlaybackInfo>,
}

fn default_voice_source() -> String {
    "hardware".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub input_device_id: Option<String>,
    pub output_device_id: Option<String>,
    #[serde(default)]
    pub virtual_mic_device_id: Option<String>,
    #[serde(default)]
    pub virtual_mic_enabled: bool,
    #[serde(default = "default_voice_source")]
    pub voice_source: String,
    pub mic_volume: f32,
    pub output_volume: f32,
    pub soundboard_volume: f32,
    pub auto_enable_mic: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            input_device_id: None,
            output_device_id: None,
            virtual_mic_device_id: None,
            virtual_mic_enabled: false,
            voice_source: default_voice_source(),
            mic_volume: 1.0,
            output_volume: 1.0,
            soundboard_volume: 0.85,
            auto_enable_mic: true,
        }
    }
}
