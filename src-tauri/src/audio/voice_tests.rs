use super::*;
use std::time::Duration;

#[test]
fn monitor_gain_does_not_change_virtual_send() {
    let voice = VoiceEngine::new(0.5, 0.0);
    let shared = &voice.shared;
    let (monitor, mut headphones) = HeapRb::<f32>::new(16).split();
    let (send, mut cable) = HeapRb::<f32>::new(16).split();
    *shared.monitor_producer.lock() = Some(monitor);
    *shared.virtual_producer.lock() = Some(send);
    shared.monitoring.store(true, Ordering::Relaxed);
    shared.virtual_mic_enabled.store(true, Ordering::Relaxed);

    for (gain, muted, expected_monitor, expected_send) in [
        (0., false, 0., 0.25),
        (2., false, 0.5, 0.25),
        (1., true, 0., 0.),
    ] {
        voice.set_output_volume(gain);
        voice.set_mic_muted(muted);
        process_audio_block(shared, &[0.5], 48_000);
        assert_eq!(headphones.try_pop(), Some(expected_monitor));
        assert_eq!(cable.try_pop(), Some(expected_send));
    }
    voice.set_mic_muted(false);
    voice.set_mic_volume(2.);
    process_audio_block(shared, &[0.9, -0.9], 48_000);
    assert_eq!(cable.try_pop(), Some(1.));
    assert_eq!(cable.try_pop(), Some(-1.));
    shared.virtual_mic_enabled.store(false, Ordering::Relaxed);
    process_audio_block(shared, &[0.2], 48_000);
    assert_eq!(cable.try_pop(), None);
}

#[cfg(target_os = "windows")]
#[test]
#[ignore = "Sends a quiet test tone to VB-CABLE. Run only outside calls or recordings."]
fn vb_cable_round_trip() {
    use cpal::traits::HostTrait;
    use std::f32::consts::TAU;
    const RENDER: &str = "CABLE Input (VB-Audio Virtual Cable)";
    const CAPTURE: &str = "CABLE Output (VB-Audio Virtual Cable)";
    const FREQ: f32 = 1000.0;
    let capture = cpal::default_host().input_devices().unwrap()
        .find(|d| d.name().ok().as_deref() == Some(CAPTURE)).expect("VB-CABLE capture missing");
    let cfg = capture.default_input_config().unwrap();
    assert_eq!(cfg.sample_format(), SampleFormat::F32);
    let channels = cfg.channels() as usize;
    let rate = cfg.sample_rate().0;
    let (tx, rx) = mpsc::sync_channel(512);
    // Measure only tone amplitude in 20 ms windows. Do not store captured audio.
    let (mut n, mut re, mut im) = (0u32, 0f32, 0f32);
    let stream = capture.build_input_stream(&cfg.into(), move |block: &[f32], _| {
        for frame in block.chunks_exact(channels) {
            let phase = TAU * FREQ * n as f32 / rate as f32;
            re += phase.cos() * frame[0];
            im += phase.sin() * frame[0];
            n += 1;
            if n >= rate / 50 {
                let _ = tx.try_send(2. * re.hypot(im) / n as f32);
                (n, re, im) = (0, 0., 0.);
            }
        }
    }, |e| eprintln!("capture error: {e}"), None).unwrap();
    stream.play().unwrap();
    let voice = VoiceEngine::new(0.99, 0.);
    let id = format!("output:{RENDER}");
    assert_eq!(resolve_output_device(Some(&id)).unwrap().1.name, RENDER);
    let board = crate::audio::soundboard::SoundboardEngine::new(0.85);
    crate::route_streams(&voice, &board, Some(id), true).unwrap();
    assert!(!voice.status().mic_active, "Routing in standby started capture");
    assert_eq!(voice.status().virtual_mic_device_name.as_deref(), Some(RENDER));
    // Connect a phone after the route is already open, as on a restored profile.
    voice.set_phone_mic_mode(true);
    voice.set_phone_sample_rate(48_000);
    // Barrier for the asynchronous sample-rate change.
    voice.set_monitoring(false, None).unwrap();
    assert!(voice.status().virtual_mic_enabled, "{:?}", voice.status().last_error);
    thread::sleep(Duration::from_millis(350));
    let tone: Vec<_> = (0..960).map(|i| 0.035 * (TAU * FREQ * i as f32 / 48_000.).sin()).collect();
    let measure = |gain, muted| {
        voice.set_output_volume(gain);
        voice.set_mic_muted(muted);
        for i in 0..55 {
            if i == 25 { while rx.try_recv().is_ok() {} }
            voice.ingest_phone_pcm(&tone, 48_000);
            thread::sleep(Duration::from_millis(20));
        }
        let mut values: Vec<_> = rx.try_iter().collect();
        assert!(values.len() >= 15, "Not enough VB-CABLE samples");
        values.sort_by(f32::total_cmp);
        values[values.len()/2]
    };
    let reference = measure(1., false);
    let zero = measure(0., false);
    let muted = measure(0., true);
    crate::route_streams(&voice, &board, None, false).unwrap();
    eprintln!("VB-CABLE {rate} Hz, median 1 kHz amplitude: monitor 100%={reference:.6}, 0%={zero:.6}, muted={muted:.6}");
    assert!(reference > 0.0001, "Reference signal missing");
    assert!(muted < reference * 0.1, "Mic mute leaked signal");
    assert!((zero/reference - 1.).abs() < 0.15, "Monitor level changed virtual send");
}

#[test]
fn missing_virtual_device_never_activates_default_output() {
    let engine = VoiceEngine::new(1., 1.);
    assert!(engine.set_virtual_mic(true, Some("output:missing-test-cable".into())).is_err());
    let state = engine.status();
    assert!(!state.virtual_mic_enabled);
    assert!(!state.mic_active);
}

#[test]
fn stalled_phone_does_not_expose_a_running_hardware_mic() {
    let voice = VoiceEngine::new(1., 1.);
    voice.set_phone_mic_mode(true);
    voice.set_monitoring(false, None).unwrap();
    // Model a late hardware callback while the phone is selected.
    voice.shared.mic_active.store(true, Ordering::Relaxed);
    voice.ingest_phone_pcm(&[0.4; 64], 48000);
    *voice.shared.last_phone_audio.lock() = Some(std::time::Instant::now() - Duration::from_secs(2));
    assert!(!voice.status().mic_active);
    assert_eq!(voice.telemetry().input_level, 0.);
    voice.ingest_phone_pcm(&[0.; 64], 48000);
    assert!(voice.telemetry().mic_active);
    voice.clear_phone_audio();
    assert!(!voice.telemetry().mic_active);
    assert!(voice.is_phone_mic_mode());
}
