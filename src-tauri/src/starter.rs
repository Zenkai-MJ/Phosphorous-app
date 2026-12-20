//! Short, original synthesized cues. Generated only when requested.
use std::f32::consts::TAU;
use crate::audio::{decoder::DecodedAudio, AudioError, SoundClip};
use crate::storage::StorageManager;

const RATE: u32 = 48_000;
pub const NAMES: [&str; 4] = ["Glass bell", "Lift off", "Pocket drums", "Power down"];

fn note(t: f32, hz: f32, decay: f32) -> f32 {
    if t < 0.0 { return 0.0; }
    let phase = TAU * t * hz;
    (phase.sin() + 0.18 * (phase * 2.01).sin()) * (-decay * t).exp() * (t * 160.0).min(1.0)
}

fn render(index: usize) -> Vec<u8> {
    let length = RATE * 2;
    let mut wav = Vec::with_capacity(44 + length as usize * 2);
    wav.extend(b"RIFF");
    wav.extend((36 + length * 2).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16u32.to_le_bytes());
    wav.extend([1, 0, 1, 0]);
    wav.extend(RATE.to_le_bytes());
    wav.extend((RATE * 2).to_le_bytes());
    wav.extend([2, 0, 16, 0]);
    wav.extend(b"data");
    wav.extend((length * 2).to_le_bytes());

    for n in 0..length {
        let t = n as f32 / RATE as f32;
        let sample = match index {
            0 => note(t, 784., 3.) + 0.48 * note(t, 1174.66, 3.5) + 0.3 * note(t, 2093., 6.),
            1 => [392., 493.88, 587.33, 783.99, 987.77].iter().enumerate()
                .map(|(i, hz)| note(t - i as f32 * 0.115, *hz, 4.5)).sum(),
            2 => [0., 0.25, 0.375, 0.75].iter().enumerate().map(|(i, start)| {
                let x = t - start;
                if x < 0. { return 0.; }
                let freq = [72., 205., 270., 98.][i];
                let phase = TAU * (freq*x + 2.2*(1. - (-60.*x).exp()));
                1.6 * phase.sin() * (-12.*x).exp()
            }).sum(),
            _ => note(t, 659.25, 6.) + note(t-0.15, 493.88, 5.) + note(t-0.32, 329.63, 3.)
                + 0.6 * note(t-0.32, 164.81, 3.),
        };
        let tail = ((2. - t) * 15.).min(1.);
        wav.extend(((sample * tail * 8200.) as i16).to_le_bytes());
    }
    wav
}

pub fn create(storage: &StorageManager, index: usize) -> Result<(SoundClip, DecodedAudio), AudioError> {
    let file = format!("{}.wav", uuid::Uuid::new_v4());
    let path = storage.clip_path(&file);
    std::fs::write(&path, render(index)).map_err(|e| AudioError::StorageError(e.to_string()))?;
    let result = storage.import_clip(&path, index);
    storage.delete_clip_file(&file);
    let (mut clip, decoded) = result?;
    clip.name = NAMES[index].into();
    clip.category = "Studio".into();
    Ok((clip, decoded))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn starter_sounds_decode_with_headroom() {
        for index in 0..NAMES.len() {
            let wav = render(index);
            let peak = wav[44..].chunks_exact(2)
                .map(|s| i16::from_le_bytes([s[0], s[1]]).unsigned_abs()).max().unwrap();
            assert!((4000..30000).contains(&peak));
            let file = std::env::temp_dir().join(format!("{}.wav", uuid::Uuid::new_v4()));
            std::fs::write(&file, wav).unwrap();
            let decoded = crate::audio::decoder::decode_audio_file(&file);
            std::fs::remove_file(file).unwrap();
            let audio = decoded.unwrap();
            assert!((audio.duration_secs - 2.).abs() < 0.01);
            assert!(audio.waveform.iter().any(|v| *v > 0.));
        }
    }
}
