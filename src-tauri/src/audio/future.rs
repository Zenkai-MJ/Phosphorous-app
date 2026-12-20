//! Architectural extension seams for Phosphorous roadmap features.
//!
//! These traits define clean boundaries so future phases (Per-Application Audio
//! Mixer via Windows WASAPI `IAudioSessionManager2` and Real-Time DSP Processing)
//! can be wired directly into the Rust audio engine without refactoring the MVP.

#![allow(dead_code)]

use serde::{Deserialize, Serialize};

/// Planned for v0.2: Per-application audio session descriptor (WASAPI IAudioSessionControl2).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppAudioSession {
    pub process_id: u32,
    pub process_name: String,
    pub display_name: String,
    pub volume: f32,
    pub muted: bool,
    pub output_device_id: Option<String>,
    pub input_device_id: Option<String>,
}

/// Planned for v0.2: Rule that automatically routes an application on launch.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppRoutingRule {
    pub executable_pattern: String,
    pub output_device_id: Option<String>,
    pub input_device_id: Option<String>,
    pub initial_volume: Option<f32>,
}

/// Trait to be implemented by the Windows WASAPI per-app session controller.
pub trait AppAudioSessionBackend: Send + Sync {
    fn list_sessions(&self) -> Result<Vec<AppAudioSession>, String>;
    fn set_session_volume(&self, process_id: u32, volume: f32) -> Result<(), String>;
    fn set_session_mute(&self, process_id: u32, muted: bool) -> Result<(), String>;
    fn route_session_output(&self, process_id: u32, device_id: &str) -> Result<(), String>;
}

/// Planned for v0.3: Real-time DSP processor inserted between mic gain and output gain.
/// Must be allocation-free inside `process_block` for glitch-free audio thread execution.
pub trait DspProcessor: Send {
    fn name(&self) -> &'static str;
    fn bypassed(&self) -> bool;
    fn set_bypassed(&mut self, bypassed: bool);
    fn prepare(&mut self, sample_rate: u32, channels: u16);
    fn process_block(&mut self, interleaved_samples: &mut [f32]);
    fn reset(&mut self);
}
