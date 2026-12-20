use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::audio::decoder::{decode_audio_file, DecodedAudio};
use crate::audio::{AppSettings, AudioError, SoundClip};

const ACCENT_PALETTE: &[&str] = &[
    "#91E3BF", "#A9CCFF", "#F8B788", "#FFAAB9", "#FDD663", "#78D9EC",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageInfo {
    pub data_dir: String,
    pub clips_dir: String,
    pub clip_count: usize,
    pub total_bytes: u64,
}

pub struct StorageManager {
    data_dir: PathBuf,
    clips_dir: PathBuf,
    library_path: PathBuf,
    settings_path: PathBuf,
}

impl StorageManager {
    pub fn new() -> Result<Self, AudioError> {
        // An explicit profile lets the packaged app run against isolated test data.
        let base = std::env::var_os("PHOSPHOROUS_PROFILE_DIR")
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
            .unwrap_or_else(|| dirs::data_dir().unwrap_or_else(|| PathBuf::from(".")).join("Phosphorous"));
        let clips_dir = base.join("soundboard");

        fs::create_dir_all(&clips_dir)
            .map_err(|e| AudioError::StorageError(format!("Failed to create app data folder: {e}")))?;

        Ok(Self {
            library_path: base.join("library.json"),
            settings_path: base.join("settings.json"),
            data_dir: base,
            clips_dir,
        })
    }

    pub fn clip_path(&self, file_name: &str) -> PathBuf {
        self.clips_dir.join(file_name)
    }

    pub fn clips_dir(&self) -> &Path {
        &self.clips_dir
    }

    pub fn load_settings(&self) -> AppSettings {
        if let Ok(raw) = fs::read_to_string(&self.settings_path) {
            if let Ok(parsed) = serde_json::from_str::<AppSettings>(&raw) {
                return parsed;
            }
        }
        AppSettings::default()
    }

    pub fn save_settings(&self, settings: &AppSettings) -> Result<(), AudioError> {
        let json = serde_json::to_string_pretty(settings)
            .map_err(|e| AudioError::StorageError(e.to_string()))?;
        fs::write(&self.settings_path, json)
            .map_err(|e| AudioError::StorageError(format!("Failed to write settings: {e}")))
    }

    pub fn load_clips(&self) -> Vec<SoundClip> {
        let Ok(raw) = fs::read_to_string(&self.library_path) else {
            return Vec::new();
        };
        let Ok(clips) = serde_json::from_str::<Vec<SoundClip>>(&raw) else {
            return Vec::new();
        };
        // Keep only clips whose managed audio files still exist on disk
        clips
            .into_iter()
            .filter(|c| self.clip_path(&c.file_name).exists())
            .collect()
    }

    pub fn save_clips(&self, clips: &[SoundClip]) -> Result<(), AudioError> {
        let json = serde_json::to_string_pretty(clips)
            .map_err(|e| AudioError::StorageError(e.to_string()))?;
        fs::write(&self.library_path, json)
            .map_err(|e| AudioError::StorageError(format!("Failed to write clip library: {e}")))
    }

    pub fn import_clip(
        &self,
        source_path: &Path,
        palette_index: usize,
    ) -> Result<(SoundClip, DecodedAudio), AudioError> {
        if !source_path.exists() {
            return Err(AudioError::StorageError(format!(
                "File does not exist: {}",
                source_path.display()
            )));
        }

        // Validate and decode before copying into managed storage
        let decoded = decode_audio_file(source_path)?;

        let ext = source_path
            .extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_ascii_lowercase())
            .unwrap_or_else(|| "wav".to_string());

        let stem = source_path
            .file_stem()
            .and_then(|s| s.to_str())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Untitled Clip".to_string());

        let id = Uuid::new_v4().to_string();
        let file_name = format!("{id}.{ext}");
        let dest_path = self.clip_path(&file_name);

        fs::copy(source_path, &dest_path).map_err(|e| {
            AudioError::StorageError(format!("Failed to copy clip into library: {e}"))
        })?;

        let file_size_bytes = fs::metadata(&dest_path).map(|m| m.len()).unwrap_or(0);
        let created_at = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);

        let accent_color = ACCENT_PALETTE[palette_index % ACCENT_PALETTE.len()].to_string();

        let clip = SoundClip {
            id,
            name: stem,
            file_name,
            format: ext.to_ascii_uppercase(),
            duration_secs: decoded.duration_secs,
            sample_rate: decoded.sample_rate,
            channels: decoded.original_channels,
            volume: 1.0,
            category: "General".to_string(),
            accent_color,
            waveform: decoded.waveform.clone(),
            file_size_bytes,
            created_at,
        };

        Ok((clip, decoded))
    }

    pub fn delete_clip_file(&self, file_name: &str) {
        let path = self.clip_path(file_name);
        let _ = fs::remove_file(path);
    }

    pub fn info(&self, clips: &[SoundClip]) -> StorageInfo {
        let total_bytes = clips.iter().map(|c| c.file_size_bytes).sum();
        StorageInfo {
            data_dir: self.data_dir.display().to_string(),
            clips_dir: self.clips_dir.display().to_string(),
            clip_count: clips.len(),
            total_bytes,
        }
    }
}
