# Phosphorous

A fast, native desktop audio utility built with **Tauri v2 (Rust WASAPI audio engine + React/TypeScript WebView2 UI)**.

[Visit the Phosphorous website](https://zenkai-mj.github.io/Phosphorous-app/) to try the interactive Studio demo.

## Studio

Open the Windows executable or use `npm run tauri:dev` for the full app. Keep headphones connected before enabling live monitoring. The power button controls capture and mute silences the voice signal. The middle display responds to voice level. Click its waveform icon to inspect the actual samples.

**Home** opens first. Use the center button to turn on or mute your mic. **Mic volume** adjusts your voice without changing headphone volume. Muting leaves soundboard clips playing. If you see **Virtual mic off**, open **Studio** to set up or enable the virtual mic for other apps.

Drop audio files onto the window or choose **Add starter sounds** for four locally generated WAV clips. Pin clips in Soundboard to put them first on the Studio page. The remaining slots fill from the library. Pinning a fifth item replaces the oldest pin. Keys **1–4** toggle pads while Studio has focus, except during form input. They are local shortcuts. The footer can stop all active clips.

Use the sun or moon beside Settings to switch between light and dark mode. The desktop remembers your choice. The phone page starts with your browser’s theme and saves its own preference for that bridge address.

Phone mic starts a local bridge. Use it only on a trusted network and stop it after use. After connecting, select **Use phone mic** on the PC. Phosphorous remembers that choice. If the phone disconnects or stops sending audio, voice pauses. Tap **Reconnect** to resume after a lost connection, or choose **Switch to PC mic** in Studio. The phone dial shows input activity. The status below it tells you whether Studio has selected the phone, muted it or routed it to the virtual mic. Tap the dial to mute or unmute the phone. Muting the phone leaves other sources and soundboard clips alone. Virtual mic output needs a compatible virtual audio device.

## Using the virtual microphone

Choose your headset mic or connected phone as the source. Keep the local output on your headphones. Enable **Virtual mic**, then choose the device shown next to **App input** in your calling app. For standard VB-CABLE, Phosphorous sends to CABLE Input and the calling app records CABLE Output. **Settings → Set up VMic → Rename mic** changes the Windows recording device name. Studio shows the sources routed to the virtual mic, even when you are monitoring locally.

**Mic gain** sets your voice level in the virtual cable. **Monitor gain** sets local monitoring and recorded test playback only. Zero monitor gain still sends your voice. Mute silences your voice while soundboard clips can continue. Turn off Virtual mic to stop sending both through that route.

## Development notes

- `npm run dev` starts a browser layout preview with sample data. Use `/?empty` to review the empty library. Native actions require Tauri.
- `npm run build` type-checks and builds the frontend.
- `cargo test --locked --manifest-path src-tauri/Cargo.toml` runs native tests.
- `npm run tauri -- build --no-bundle` creates a standalone executable for systems with WebView2.
- On Windows run `.\build-windows.ps1` to rebuild `release\Phosphorous.exe`. It keeps Cargo's cache under LocalAppData unless you already set `CARGO_TARGET_DIR`.
- `PHOSPHOROUS_PROFILE_DIR` optionally overrides the native settings and library directory with an absolute path for testing. Pinned IDs use WebView storage.

## MVP Features (v0.1)

- **Native Rust Audio Engine (`src-tauri/src/audio/`)**
  - Direct OS audio hardware enumeration and streaming via `cpal` (Windows WASAPI).
  - Pure-Rust decoding (`symphonia`) supporting **WAV, MP3, OGG, FLAC, M4A, and AAC**.
  - Lock-free real-time ring buffer (`ringbuf`) for microphone live monitoring with automatic linear resampling.
  - Managed local audio clip library (`%APPDATA%/Phosphorous/soundboard/`) with persistent JSON metadata and precomputed waveforms.
- **Soundboard**
  - Import clips via native OS file dialog or drag-and-drop anywhere in the app.
  - Individual clip cards with real-time waveform progress, Play/Stop, Stop All, search & category filters, custom pad colors, per-clip gain, and master soundboard volume.
- **Voice Controls**
  - Hardware input/output device selection with live device scanning.
  - Precision Microphone Volume and Voice Output Volume sliders (0–200% with dB readout; double-click to reset to 100%).
  - Clear visual microphone activity indicator, real-time oscilloscope waveform, and dual segmented LED VU meters with peak-hold and clipping detection.
  - Dual Microphone Playback Test modes: **Live Voice Monitoring** (real-time loopback) and **Record & Playback Test** (feedback-free 6s capture & hear-back).
- **Scalable Roadmap Architecture**
  - Dedicated `AppAudioSessionBackend` and `DspProcessor` traits in `src-tauri/src/audio/future.rs` ready for v0.2 (Per-Application Audio Mixer via WASAPI `IAudioSessionManager2`) and v0.3 (Real-Time DSP Processing Rack).

## Development

```bash
# Install frontend dependencies
npm install

# Run Phosphorous in development mode (hot-reloading UI + native Rust audio backend)
npm run tauri:dev

# Build production installer / desktop executable
npm run tauri:build
```
