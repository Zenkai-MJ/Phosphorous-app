mod audio;
mod storage;
mod starter;

use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use parking_lot::Mutex;
use serde::Serialize;
use tauri::{Emitter, Manager, State};

use audio::devices::list_devices;
use audio::phone_mic::{PhoneMicBridge, PhoneMicStatus};
use audio::soundboard::SoundboardEngine;
use audio::virtual_mic::{
    rename_virtual_mic as run_rename_virtual_mic, detect_virtual_mic,
    install_virtual_mic_driver as run_install_virtual_mic, VirtualMicState,
};
use audio::voice::VoiceEngine;
use audio::{AppSettings, AudioDeviceList, AudioTelemetry, SoundClip, VoiceStatus};
use storage::{StorageInfo, StorageManager};

struct AppState {
    storage: StorageManager,
    voice: Arc<VoiceEngine>,
    soundboard: Arc<SoundboardEngine>,
    phone_bridge: Arc<PhoneMicBridge>,
    settings: Mutex<AppSettings>,
    clips: Mutex<Vec<SoundClip>>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ImportResult {
    imported: Vec<SoundClip>,
    errors: Vec<String>,
}

#[tauri::command]
fn get_audio_devices() -> AudioDeviceList {
    list_devices()
}

#[tauri::command]
fn get_settings(state: State<'_, AppState>) -> AppSettings {
    state.settings.lock().clone()
}

#[tauri::command]
fn save_settings(state: State<'_, AppState>, settings: AppSettings) -> Result<AppSettings, String> {
    state.voice.set_mic_volume(settings.mic_volume);
    state.voice.set_output_volume(settings.output_volume);
    state
        .soundboard
        .set_master_volume(settings.soundboard_volume);

    state.storage.save_settings(&settings)?;
    *state.settings.lock() = settings.clone();
    Ok(settings)
}

#[tauri::command]
fn reset_settings(state: State<'_, AppState>) -> Result<AppSettings, String> {
    let defaults = AppSettings::default();
    // Reset the live routes too. Never start a previously disabled mic on reset.
    let was_active = state.voice.status().mic_active && !state.voice.is_phone_mic_mode();
    state.phone_bridge.stop();
    state.voice.stop_mic()?;
    state.voice.set_phone_mic_mode(false);
    state.voice.prefer_input(None);
    state.soundboard.set_virtual_device(None)?;
    state.voice.set_virtual_mic(false, Some(String::new()))?;
    let devices = list_devices();
    if let Some(output) = devices.outputs.first() {
        state.voice.set_output_device(Some(output.id.clone()))?;
        state.soundboard.set_output_device(Some(output.id.clone()))?;
    }
    if was_active {
        if let Some(input) = devices.inputs.first() {
            state.voice.start_mic(Some(input.id.clone()))?;
        }
    }
    state.voice.set_mic_volume(defaults.mic_volume);
    state.voice.set_output_volume(defaults.output_volume);
    state
        .soundboard
        .set_master_volume(defaults.soundboard_volume);
    state.storage.save_settings(&defaults)?;
    *state.settings.lock() = defaults.clone();
    Ok(defaults)
}

#[tauri::command]
fn get_storage_info(state: State<'_, AppState>) -> StorageInfo {
    let clips = state.clips.lock();
    state.storage.info(&clips)
}

#[tauri::command]
fn open_clips_folder(state: State<'_, AppState>) -> Result<(), String> {
    let dir = state.storage.clips_dir();
    #[cfg(target_os = "windows")]
    {
        Command::new("explorer")
            .arg(dir)
            .spawn()
            .map_err(|e| format!("Failed to open Explorer: {e}"))?;
    }
    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .arg(dir)
            .spawn()
            .map_err(|e| format!("Failed to open Finder: {e}"))?;
    }
    #[cfg(target_os = "linux")]
    {
        Command::new("xdg-open")
            .arg(dir)
            .spawn()
            .map_err(|e| format!("Failed to open file manager: {e}"))?;
    }
    Ok(())
}

#[tauri::command]
fn open_external_url(url: String) -> Result<(), String> {
    if !url.starts_with("https://") {
        return Err("Only HTTPS URLs can be opened.".into());
    }
    #[cfg(target_os = "windows")]
    {
        Command::new("cmd")
            .args(["/C", "start", "", &url])
            .spawn()
            .map_err(|e| format!("Failed to open browser: {e}"))?;
    }
    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .arg(&url)
            .spawn()
            .map_err(|e| format!("Failed to open browser: {e}"))?;
    }
    #[cfg(target_os = "linux")]
    {
        Command::new("xdg-open")
            .arg(&url)
            .spawn()
            .map_err(|e| format!("Failed to open browser: {e}"))?;
    }
    Ok(())
}

#[tauri::command]
fn set_virtual_mic_device(
    state: State<'_, AppState>,
    device_id: Option<String>,
) -> Result<VoiceStatus, String> {
    let target = device_id.filter(|id| !id.is_empty());
    let enabled = target.is_some() && state.voice.status().virtual_mic_enabled;
    apply_virtual_route(&state, target, enabled)
}

// Voice and clip playback share a switch. Fail closed if either route fails.
fn route_streams(
    voice: &VoiceEngine,
    soundboard: &SoundboardEngine,
    target: Option<String>,
    enabled: bool,
) -> Result<(), String> {
    // The stereo and 16-channel VB-CABLE inputs can contend for one driver.
    // Release the previous clip stream before opening a different voice endpoint.
    if enabled && voice.status().virtual_mic_device_id != target {
        soundboard.set_virtual_device(None)?;
    }
    let result = voice.set_virtual_mic(enabled, Some(target.clone().unwrap_or_default()))
        .and_then(|_| soundboard.set_virtual_device(if enabled { target } else { None }));
    if let Err(err) = result {
        let _ = voice.set_virtual_mic(false, None);
        let _ = soundboard.set_virtual_device(None);
        let message = err.to_string();
        if message.contains("0x8889000A") {
            return Err("Virtual cable is busy. Close other cable senders and select the stereo CABLE Input.".into());
        }
        return Err(message);
    }
    Ok(())
}

fn apply_virtual_route(
    state: &AppState,
    target: Option<String>,
    enabled: bool,
) -> Result<VoiceStatus, String> {
    let mut settings = state.settings.lock();
    let result = route_streams(&state.voice, &state.soundboard, target.clone(), enabled);
    settings.virtual_mic_enabled = enabled && result.is_ok();
    if result.is_ok() {
        settings.virtual_mic_device_id = target;
    }
    if let Err(err) = state.storage.save_settings(&settings) {
        settings.virtual_mic_enabled = false;
        let _ = route_streams(&state.voice, &state.soundboard, None, false);
        return Err(err.into());
    }
    result?;
    Ok(state.voice.status())
}

#[tauri::command]
fn get_virtual_mic_state(state: State<'_, AppState>) -> VirtualMicState {
    let (enabled, preferred) = {
        let s = state.settings.lock();
        (s.virtual_mic_enabled, s.virtual_mic_device_id.clone())
    };
    let detected = detect_virtual_mic(enabled, preferred.as_deref());

    // Auto-select detected virtual cable render endpoint if none saved yet
    if preferred.is_none() {
        if let Some(ref rid) = detected.render_device_id {
            let mut s = state.settings.lock();
            s.virtual_mic_device_id = Some(rid.clone());
            let _ = state.storage.save_settings(&s);
            let _ = state.voice.set_virtual_mic(s.virtual_mic_enabled, Some(rid.clone()));
        }
    }

    detected
}

#[tauri::command]
fn install_virtual_mic_driver() -> Result<String, String> {
    run_install_virtual_mic()
}

#[tauri::command]
async fn rename_virtual_mic(current: String, name: String) -> Result<(), String> {
    std::thread::spawn(move || run_rename_virtual_mic(current, name))
        .join().map_err(|_| "Could not contact Windows audio.".to_string())?
}

#[tauri::command]
fn set_voice_source(state: State<'_, AppState>, source: String) -> Result<VoiceStatus, String> {
    if source == "phone" && !state.phone_bridge.status().connected {
        return Err("Connect a phone first.".into());
    }
    match source.as_str() {
        "phone" => state.voice.set_phone_mic_mode(true),
        "hardware" if state.voice.is_phone_mic_mode() => {
            let input_id = state.settings.lock().input_device_id.clone();
            state.voice.set_phone_mic_mode(false);
            if let Err(err) = state.voice.start_mic(input_id) {
                state.voice.set_phone_mic_mode(true);
                return Err(err.to_string());
            }
        }
        "hardware" => return Ok(state.voice.status()),
        _ => return Err("Choose PC mic or phone mic.".into()),
    }
    let mut settings = state.settings.lock();
    settings.voice_source = source;
    state.storage.save_settings(&settings)?;
    Ok(state.voice.status())
}

#[tauri::command]
fn set_virtual_mic_enabled(
    state: State<'_, AppState>,
    enabled: bool,
) -> Result<VoiceStatus, String> {
    let preferred = state.settings.lock().virtual_mic_device_id.clone();
    let target = if enabled && preferred.is_none() {
        detect_virtual_mic(false, None).render_device_id
    } else {
        preferred
    };
    apply_virtual_route(&state, target, enabled)
}

#[tauri::command]
fn get_phone_mic_status(state: State<'_, AppState>) -> PhoneMicStatus {
    state.phone_bridge.status()
}

#[tauri::command]
fn start_phone_mic_server(state: State<'_, AppState>) -> Result<PhoneMicStatus, String> {
    state.phone_bridge.start()
}

#[tauri::command]
fn stop_phone_mic_server(state: State<'_, AppState>) -> PhoneMicStatus {
    state.phone_bridge.stop()
}

#[tauri::command]
fn get_voice_status(state: State<'_, AppState>) -> VoiceStatus {
    state.voice.status()
}

#[tauri::command]
fn start_microphone(
    state: State<'_, AppState>,
    device_id: Option<String>,
) -> Result<VoiceStatus, String> {
    let chosen = device_id.or_else(|| state.settings.lock().input_device_id.clone());
    state.voice.start_mic(chosen.clone())?;
    if chosen.is_some() {
        let mut settings = state.settings.lock();
        settings.input_device_id = chosen;
        let _ = state.storage.save_settings(&settings);
    }
    Ok(state.voice.status())
}

#[tauri::command]
fn stop_microphone(state: State<'_, AppState>) -> Result<VoiceStatus, String> {
    state.voice.stop_mic()?;
    state.soundboard.set_virtual_device(None)?;
    let mut settings = state.settings.lock();
    settings.virtual_mic_enabled = false;
    state.storage.save_settings(&settings)?;
    Ok(state.voice.status())
}

#[tauri::command]
fn set_input_device(state: State<'_, AppState>, device_id: String) -> Result<VoiceStatus, String> {
    // Choosing a device in standby must not start capture.
    if state.voice.status().mic_active && !state.voice.is_phone_mic_mode() {
        state.voice.start_mic(Some(device_id.clone()))?;
    }
    let mut settings = state.settings.lock();
    state.voice.prefer_input(Some(device_id.clone()));
    settings.input_device_id = Some(device_id);
    state.storage.save_settings(&settings)?;
    Ok(state.voice.status())
}

#[tauri::command]
fn set_output_device(state: State<'_, AppState>, device_id: String) -> Result<VoiceStatus, String> {
    {
        let mut settings = state.settings.lock();
        settings.output_device_id = Some(device_id.clone());
        let _ = state.storage.save_settings(&settings);
    }
    state.voice.set_output_device(Some(device_id.clone()))?;
    state.soundboard.set_output_device(Some(device_id))?;
    Ok(state.voice.status())
}

#[tauri::command]
fn set_mic_volume(state: State<'_, AppState>, volume: f32) -> Result<(), String> {
    let clamped = volume.clamp(0.0, 2.0);
    state.voice.set_mic_volume(clamped);
    let mut settings = state.settings.lock();
    settings.mic_volume = clamped;
    let _ = state.storage.save_settings(&settings);
    Ok(())
}

#[tauri::command]
fn set_output_volume(state: State<'_, AppState>, volume: f32) -> Result<(), String> {
    let clamped = volume.clamp(0.0, 2.0);
    state.voice.set_output_volume(clamped);
    let mut settings = state.settings.lock();
    settings.output_volume = clamped;
    let _ = state.storage.save_settings(&settings);
    Ok(())
}

#[tauri::command]
fn set_mic_muted(state: State<'_, AppState>, muted: bool) -> VoiceStatus {
    state.voice.set_mic_muted(muted);
    state.voice.status()
}

#[tauri::command]
fn set_monitoring(state: State<'_, AppState>, enabled: bool) -> Result<VoiceStatus, String> {
    let out_id = state.settings.lock().output_device_id.clone();
    state.voice.set_monitoring(enabled, out_id)?;
    Ok(state.voice.status())
}

#[tauri::command]
fn start_test_recording(state: State<'_, AppState>) -> Result<VoiceStatus, String> {
    state.voice.start_test_recording()?;
    Ok(state.voice.status())
}

#[tauri::command]
fn stop_test_recording(state: State<'_, AppState>) -> Result<VoiceStatus, String> {
    state.voice.stop_test_recording()?;
    Ok(state.voice.status())
}

#[tauri::command]
fn play_test_recording(state: State<'_, AppState>) -> Result<VoiceStatus, String> {
    let out_id = state.settings.lock().output_device_id.clone();
    state.voice.play_test_recording(out_id)?;
    Ok(state.voice.status())
}

#[tauri::command]
fn stop_test_playback(state: State<'_, AppState>) -> Result<VoiceStatus, String> {
    state.voice.stop_test_playback()?;
    Ok(state.voice.status())
}

#[tauri::command]
fn list_clips(state: State<'_, AppState>) -> Vec<SoundClip> {
    state.clips.lock().clone()
}

#[tauri::command]
fn add_starter_sounds(state: State<'_, AppState>) -> Result<ImportResult, String> {
    let mut clips = state.clips.lock();
    let mut pending = Vec::new();
    let mut errors = Vec::new();
    for (i, name) in starter::NAMES.iter().enumerate() {
        if clips.iter().any(|clip| clip.name == *name && clip.category == "Studio") {
            continue;
        }
        match starter::create(&state.storage, i) {
            Ok(pair) => pending.push(pair),
            Err(e) => errors.push(format!("{name}: {e}")),
        }
    }
    let imported: Vec<_> = pending.iter().map(|(c, _)| c.clone()).collect();
    if !imported.is_empty() {
        let mut next = clips.clone();
        next.extend_from_slice(&imported);
        if let Err(err) = state.storage.save_clips(&next) {
            for clip in &imported {
                state.storage.delete_clip_file(&clip.file_name);
            }
            return Err(err.into());
        }
        *clips = next;
        for (clip, decoded) in pending {
            state.soundboard.cache_decoded(clip.id, decoded);
        }
    }
    Ok(ImportResult { imported, errors })
}

#[tauri::command]
fn import_clips(state: State<'_, AppState>, paths: Vec<String>) -> Result<ImportResult, String> {
    let mut imported = Vec::new();
    let mut errors = Vec::new();

    let mut clips_guard = state.clips.lock();
    let mut next_idx = clips_guard.len();

    for raw_path in paths {
        let path = PathBuf::from(&raw_path);
        match state.storage.import_clip(&path, next_idx) {
            Ok((clip, decoded)) => {
                state.soundboard.cache_decoded(clip.id.clone(), decoded);
                clips_guard.push(clip.clone());
                imported.push(clip);
                next_idx += 1;
            }
            Err(e) => {
                let file_label = path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or(&raw_path);
                errors.push(format!("{file_label}: {e}"));
            }
        }
    }

    if !imported.is_empty() {
        state.storage.save_clips(&clips_guard)?;
    }

    Ok(ImportResult { imported, errors })
}

#[tauri::command]
fn update_clip(
    state: State<'_, AppState>,
    id: String,
    name: String,
    category: String,
    accent_color: String,
    volume: f32,
) -> Result<SoundClip, String> {
    let mut clips = state.clips.lock();
    let clip = clips
        .iter_mut()
        .find(|c| c.id == id)
        .ok_or_else(|| format!("Clip not found: {id}"))?;

    let trimmed = name.trim();
    if !trimmed.is_empty() {
        clip.name = trimmed.to_string();
    }
    let cat = category.trim();
    if !cat.is_empty() {
        clip.category = cat.to_string();
    }
    if !accent_color.trim().is_empty() {
        clip.accent_color = accent_color;
    }
    clip.volume = volume.clamp(0.0, 1.5);

    let updated = clip.clone();
    state.soundboard.set_clip_volume(&id, updated.volume);
    state.storage.save_clips(&clips)?;
    Ok(updated)
}

#[tauri::command]
fn delete_clip(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let mut clips = state.clips.lock();
    if let Some(pos) = clips.iter().position(|c| c.id == id) {
        let removed = clips.remove(pos);
        state.soundboard.evict_cache(&removed.id);
        state.storage.delete_clip_file(&removed.file_name);
        state.storage.save_clips(&clips)?;
    }
    Ok(())
}

#[tauri::command]
fn play_clip(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let clip = {
        let clips = state.clips.lock();
        clips
            .iter()
            .find(|c| c.id == id)
            .cloned()
            .ok_or_else(|| format!("Clip not found: {id}"))?
    };

    let path = state.storage.clip_path(&clip.file_name);
    if !path.exists() {
        return Err(format!(
            "Audio file for '{}' is missing from disk.",
            clip.name
        ));
    }

    let (out_id, virt_id) = {
        let s = state.settings.lock();
        let v = if s.virtual_mic_enabled && state.voice.status().virtual_mic_enabled {
            s.virtual_mic_device_id.clone()
        } else {
            None
        };
        (s.output_device_id.clone(), v)
    };
    state
        .soundboard
        .play_clip(&clip.id, path, clip.volume, out_id, virt_id)?;
    Ok(())
}

#[tauri::command]
fn stop_clip(state: State<'_, AppState>, id: String) {
    state.soundboard.stop_clip(&id);
}

#[tauri::command]
fn stop_all_clips(state: State<'_, AppState>) {
    state.soundboard.stop_all();
}

#[tauri::command]
fn set_soundboard_volume(state: State<'_, AppState>, volume: f32) -> Result<(), String> {
    let clamped = volume.clamp(0.0, 1.5);
    state.soundboard.set_master_volume(clamped);
    let mut settings = state.settings.lock();
    settings.soundboard_volume = clamped;
    let _ = state.storage.save_settings(&settings);
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let storage = StorageManager::new().expect("Failed to initialize Phosphorous storage");
    let mut settings = storage.load_settings();
    let clips = storage.load_clips();

    let voice = Arc::new(VoiceEngine::new(settings.mic_volume, settings.output_volume));
    voice.prefer_input(settings.input_device_id.clone());
    let soundboard = Arc::new(SoundboardEngine::new(settings.soundboard_volume));
    let phone_bridge = Arc::new(PhoneMicBridge::new(Arc::clone(&voice)));

    // Auto-detect installed virtual cable and clear any stale non-virtual device binding
    {
        let detected = detect_virtual_mic(false, settings.virtual_mic_device_id.as_deref());
        if detected.driver_installed {
            if settings.virtual_mic_device_id != detected.render_device_id {
                settings.virtual_mic_device_id = detected.render_device_id;
                let _ = storage.save_settings(&settings);
            }
        } else if settings.virtual_mic_device_id.is_some() || settings.virtual_mic_enabled {
            settings.virtual_mic_device_id = None;
            settings.virtual_mic_enabled = false;
            let _ = storage.save_settings(&settings);
        }
    }

    // Apply saved output & virtual microphone preferences if available
    if let Some(ref out_id) = settings.output_device_id {
        let _ = voice.set_output_device(Some(out_id.clone()));
        let _ = soundboard.set_output_device(Some(out_id.clone()));
    }
    if settings.voice_source == "phone" {
        voice.set_phone_mic_mode(true);
    } else if settings.auto_enable_mic {
        let _ = voice.start_mic(settings.input_device_id.clone());
    }
    if settings.virtual_mic_device_id.is_some() {
        if let Err(err) = route_streams(
            &voice, &soundboard, settings.virtual_mic_device_id.clone(), settings.virtual_mic_enabled,
        ) {
            eprintln!("Could not restore virtual mic: {err}");
            settings.virtual_mic_enabled = false;
            let _ = storage.save_settings(&settings);
        }
    }

    let voice_for_telemetry = Arc::clone(&voice);
    let sb_for_telemetry = Arc::clone(&soundboard);
    let phone_for_telemetry = Arc::clone(&phone_bridge);

    let app_state = AppState {
        storage,
        voice,
        soundboard,
        phone_bridge,
        settings: Mutex::new(settings),
        clips: Mutex::new(clips),
    };

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(app_state)
        .setup(move |app| {
            let handle = app.handle().clone();
            thread::Builder::new()
                .name("phosphorous-telemetry".to_string())
                .spawn(move || loop {
                    thread::sleep(Duration::from_millis(33));
                    if handle.get_webview_window("main").is_none() {
                        continue;
                    }
                    let v = voice_for_telemetry.telemetry();
                    let active_clips = sb_for_telemetry.active_playbacks();
                    let phone_st = phone_for_telemetry.status();
                    let payload = AudioTelemetry {
                        mic_active: v.mic_active,
                        mic_muted: v.mic_muted,
                        monitoring: v.monitoring,
                        virtual_mic_enabled: v.virtual_mic_enabled,
                        voice_source: if voice_for_telemetry.is_phone_mic_mode() {
                            "phone".to_string()
                        } else {
                            "hardware".to_string()
                        },
                        sending_clips: sb_for_telemetry.sending_clips(),
                        phone_muted: phone_st.muted,
                        phone_mic_connected: phone_st.connected,
                        phone_mic_device: phone_st.device_name,
                        phone_packets: phone_st.packets_received,
                        test_recording: v.test_recording,
                        test_playing: v.test_playing,
                        has_test_recording: v.has_test_recording,
                        test_recording_secs: v.test_recording_secs,
                        input_level: v.input_level,
                        output_level: v.output_level,
                        input_db: v.input_db,
                        output_db: v.output_db,
                        clipping: v.clipping,
                        waveform: v.waveform,
                        active_clips,
                    };
                    let _ = handle.emit("audio://telemetry", payload);
                })
                .expect("Failed to spawn telemetry thread");
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_audio_devices,
            get_settings,
            save_settings,
            reset_settings,
            get_storage_info,
            open_clips_folder,
            open_external_url,
            set_virtual_mic_device,
            set_virtual_mic_enabled,
            get_virtual_mic_state,
            install_virtual_mic_driver,
            rename_virtual_mic,
            set_voice_source,
            get_phone_mic_status,
            start_phone_mic_server,
            stop_phone_mic_server,
            get_voice_status,
            start_microphone,
            stop_microphone,
            set_input_device,
            set_output_device,
            set_mic_volume,
            set_output_volume,
            set_mic_muted,
            set_monitoring,
            start_test_recording,
            stop_test_recording,
            play_test_recording,
            stop_test_playback,
            list_clips,
            add_starter_sounds,
            import_clips,
            update_clip,
            delete_clip,
            play_clip,
            stop_clip,
            stop_all_clips,
            set_soundboard_volume,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Phosphorous");
}
