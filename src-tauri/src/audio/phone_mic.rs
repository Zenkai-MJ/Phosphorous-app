use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;

use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::State;
use axum::response::{Html, IntoResponse};
use axum::routing::get;
use axum::Router;
use axum_server::tls_rustls::RustlsConfig;
use axum_server::Handle;
use parking_lot::Mutex;
use qrcode::render::svg;
use qrcode::QrCode;
use rcgen::{CertificateParams, DnType, KeyPair, SanType};
use serde::{Deserialize, Serialize};

use super::voice::VoiceEngine;

const MOBILE_HTML: &str = include_str!("mobile_client.html");
const DEFAULT_HTTPS_PORT: u16 = 8765;
const DEFAULT_USB_PORT: u16 = 8766;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PhoneMicStatus {
    pub server_running: bool,
    pub connected: bool,
    pub muted: bool,
    pub active_as_mic: bool,
    pub device_name: Option<String>,
    pub sample_rate: u32,
    pub packets_received: u64,
    pub local_ip: String,
    pub https_port: u16,
    pub usb_port: u16,
    pub connect_url: String,
    pub usb_url: String,
    pub qr_svg: String,
    pub last_error: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct MobileControl {
    #[serde(rename = "type")]
    msg_type: String,
    device: Option<String>,
    muted: Option<bool>,
    sample_rate: Option<u32>,
}

struct BridgeRuntime {
    https_handle: Handle,
    usb_handle: Handle,
}

#[derive(Default)]
struct Session {
    id: u64,
    connected: bool,
    device: Option<String>,
    packets: u64,
    muted: bool,
}

impl Session {
    fn reset(&mut self, voice: &VoiceEngine, connected: bool) {
        voice.clear_phone_audio();
        *self = Self { id: self.id.wrapping_add(1), connected, ..Self::default() };
    }

    fn disconnect(&mut self, voice: &VoiceEngine, id: u64) {
        if self.id == id {
            self.reset(voice, false);
        }
    }
}

struct SharedBridgeState {
    voice: Arc<VoiceEngine>,
    server_running: AtomicBool,
    session: Mutex<Session>,
    sample_rate: AtomicU32,
    local_ip: Mutex<String>,
    https_port: AtomicU32,
    usb_port: AtomicU32,
    qr_svg: Mutex<String>,
    last_error: Mutex<Option<String>>,
    runtime: Mutex<Option<BridgeRuntime>>,
}

pub struct PhoneMicBridge {
    shared: Arc<SharedBridgeState>,
    rt: tokio::runtime::Runtime,
}

impl PhoneMicBridge {
    pub fn new(voice: Arc<VoiceEngine>) -> Self {
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();

        let ip = detect_local_ip();
        let url = format!("https://{ip}:{DEFAULT_HTTPS_PORT}");
        let qr = build_qr_svg(&url);

        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .thread_name("phosphorous-phone-bridge")
            .build()
            .expect("Failed to initialize tokio runtime for phone mic bridge");

        let shared = Arc::new(SharedBridgeState {
            voice,
            server_running: AtomicBool::new(false),
            session: Mutex::new(Session::default()),
            sample_rate: AtomicU32::new(48_000),
            local_ip: Mutex::new(ip),
            https_port: AtomicU32::new(DEFAULT_HTTPS_PORT as u32),
            usb_port: AtomicU32::new(DEFAULT_USB_PORT as u32),
            qr_svg: Mutex::new(qr),
            last_error: Mutex::new(None),
            runtime: Mutex::new(None),
        });

        Self { shared, rt }
    }

    pub fn start(&self) -> Result<PhoneMicStatus, String> {
        if self.shared.server_running.load(Ordering::Relaxed) {
            return Ok(self.status());
        }

        let ip = detect_local_ip();
        let https_port = pick_free_port(DEFAULT_HTTPS_PORT);
        let usb_port = pick_free_port(DEFAULT_USB_PORT);
        let connect_url = format!("https://{ip}:{https_port}");
        let qr = build_qr_svg(&connect_url);

        let (cert_pem, key_pem) = generate_self_signed_cert(&ip)?;

        let tls_config = self
            .rt
            .block_on(RustlsConfig::from_pem(
                cert_pem.into_bytes(),
                key_pem.into_bytes(),
            ))
            .map_err(|e| format!("TLS setup failed: {e}"))?;

        let router = Router::new()
            .route("/", get(serve_mobile_page))
            .route("/ws", get(ws_handler))
            .with_state(Arc::clone(&self.shared));

        let usb_router = router.clone();

        let https_addr = SocketAddr::from(([0, 0, 0, 0], https_port));
        let usb_addr = SocketAddr::from(([127, 0, 0, 1], usb_port));

        let https_handle = Handle::new();
        let usb_handle = Handle::new();

        let https_handle_clone = https_handle.clone();
        let shared_err_https = Arc::clone(&self.shared);
        self.rt.spawn(async move {
            if let Err(e) = axum_server::bind_rustls(https_addr, tls_config)
                .handle(https_handle_clone)
                .serve(router.into_make_service())
                .await
            {
                *shared_err_https.last_error.lock() = Some(format!("Wi-Fi server error: {e}"));
                shared_err_https
                    .server_running
                    .store(false, Ordering::Relaxed);
            }
        });

        let usb_handle_clone = usb_handle.clone();
        self.rt.spawn(async move {
            let _ = axum_server::bind(usb_addr)
                .handle(usb_handle_clone)
                .serve(usb_router.into_make_service())
                .await;
        });

        *self.shared.local_ip.lock() = ip;
        self.shared
            .https_port
            .store(https_port as u32, Ordering::Relaxed);
        self.shared
            .usb_port
            .store(usb_port as u32, Ordering::Relaxed);
        *self.shared.qr_svg.lock() = qr;
        *self.shared.last_error.lock() = None;
        *self.shared.runtime.lock() = Some(BridgeRuntime {
            https_handle,
            usb_handle,
        });
        self.shared.server_running.store(true, Ordering::Relaxed);

        Ok(self.status())
    }

    pub fn stop(&self) -> PhoneMicStatus {
        if let Some(rt_handles) = self.shared.runtime.lock().take() {
            rt_handles.https_handle.shutdown();
            rt_handles.usb_handle.shutdown();
        }
        self.shared.server_running.store(false, Ordering::Relaxed);
        self.shared.session.lock().reset(&self.shared.voice, false);
        self.status()
    }

    pub fn status(&self) -> PhoneMicStatus {
        let ip = self.shared.local_ip.lock().clone();
        let https_port = self.shared.https_port.load(Ordering::Relaxed) as u16;
        let usb_port = self.shared.usb_port.load(Ordering::Relaxed) as u16;
        let session = self.shared.session.lock();
        PhoneMicStatus {
            server_running: self.shared.server_running.load(Ordering::Relaxed),
            connected: session.connected,
            muted: session.muted,
            active_as_mic: self.shared.voice.is_phone_mic_mode(),
            device_name: session.device.clone(),
            sample_rate: self.shared.sample_rate.load(Ordering::Relaxed),
            packets_received: session.packets,
            connect_url: format!("https://{ip}:{https_port}"),
            usb_url: format!("http://localhost:{usb_port}"),
            local_ip: ip,
            https_port,
            usb_port,
            qr_svg: self.shared.qr_svg.lock().clone(),
            last_error: self.shared.last_error.lock().clone(),
        }
    }
}

async fn serve_mobile_page() -> impl IntoResponse {
    ([(axum::http::header::CACHE_CONTROL, "no-store")], Html(MOBILE_HTML))
}

async fn ws_handler(
    ws: WebSocketUpgrade,
    State(state): State<Arc<SharedBridgeState>>,
) -> impl IntoResponse {
    ws.on_upgrade(move |socket| handle_phone_socket(socket, state))
}

// Reply only to the current phone. No device names, audio or settings leave the PC.
fn phone_route(voice: &VoiceEngine) -> &'static str {
    if !voice.is_phone_mic_mode() {
        return "unselected";
    }
    let state = voice.status();
    if state.mic_muted {
        "muted"
    } else if state.mic_volume == 0.0 {
        "zero"
    } else if !state.mic_active {
        "waiting"
    } else if state.virtual_mic_enabled {
        "virtual"
    } else {
        "local"
    }
}

async fn handle_phone_socket(mut socket: WebSocket, state: Arc<SharedBridgeState>) {
    let id = {
        let mut session = state.session.lock();
        if !state.server_running.load(Ordering::Relaxed) {
            return;
        }
        session.reset(&state.voice, true);
        state.sample_rate.store(48_000, Ordering::Relaxed);
        session.id
    };
    let mut current_rate: u32 = 48_000;
    let mut f32_buf: Vec<f32> = Vec::with_capacity(2048);

    loop {
        let incoming = tokio::time::timeout(std::time::Duration::from_secs(1), socket.recv()).await;
        // The phone uses these replies to notice an interrupted connection.
        // Never hold the session lock across a network write.
        if let Ok(Some(Ok(Message::Text(text)))) = &incoming {
            if text.as_str() == "route?" {
                if state.session.lock().id != id { return; }
                let reply = Message::Text(phone_route(&state.voice).into());
                let sent = tokio::time::timeout(std::time::Duration::from_secs(1), socket.send(reply)).await;
                if !matches!(sent, Ok(Ok(()))) { break; }
                continue;
            }
        }
        let mut session = state.session.lock();
        if session.id != id {
            return;
        }
        let msg = match incoming {
            Ok(Some(Ok(msg))) => msg,
            Err(_) => continue,
            _ => break,
        };
        match msg {
            Message::Text(text) => {
                if let Ok(hello) = serde_json::from_str::<MobileControl>(&text) {
                    if hello.msg_type == "mute" {
                        session.muted = hello.muted.unwrap_or(false);
                        if session.muted { state.voice.clear_phone_audio(); }
                    } else if hello.msg_type == "hello" {
                        if let Some(rate) = hello.sample_rate {
                            current_rate = rate.clamp(8_000, 96_000);
                            state.sample_rate.store(current_rate, Ordering::Relaxed);
                        }
                        if let Some(dev) = hello.device {
                            session.device = Some(dev);
                        }
                    }
                }
            }
            Message::Binary(bytes) => {
                if bytes.len() < 2 || bytes.len() % 2 != 0 {
                    continue;
                }
                f32_buf.clear();
                for chunk in bytes.chunks_exact(2) {
                    let s = i16::from_le_bytes([chunk[0], chunk[1]]);
                    f32_buf.push(s as f32 / 32768.0);
                }
                session.packets += 1;
                if !state.voice.is_phone_mic_mode() { continue; }
                if session.muted { f32_buf.fill(0.0); }
                state.voice.set_phone_sample_rate(current_rate);
                state.voice.ingest_phone_pcm(&f32_buf, current_rate);
            }
            Message::Close(_) => break,
            _ => {}
        }
    }

    state.session.lock().disconnect(&state.voice, id);
}

pub fn detect_local_ip() -> String {
    if let Ok(sock) = UdpSocket::bind("0.0.0.0:0") {
        if sock.connect("8.8.8.8:80").is_ok() {
            if let Ok(addr) = sock.local_addr() {
                if let IpAddr::V4(ip) = addr.ip() {
                    if !ip.is_loopback() {
                        return ip.to_string();
                    }
                }
            }
        }
    }
    "127.0.0.1".to_string()
}

fn pick_free_port(preferred: u16) -> u16 {
    for port in preferred..preferred + 12 {
        if std::net::TcpListener::bind(("0.0.0.0", port)).is_ok() {
            return port;
        }
    }
    preferred
}

fn generate_self_signed_cert(lan_ip: &str) -> Result<(String, String), String> {
    let mut params = CertificateParams::new(vec!["localhost".to_string()])
        .map_err(|e| format!("Cert params error: {e}"))?;
    params
        .distinguished_name
        .push(DnType::CommonName, "Phosphorous Phone Mic");
    params
        .subject_alt_names
        .push(SanType::IpAddress(IpAddr::V4(Ipv4Addr::LOCALHOST)));

    if let Ok(ip) = lan_ip.parse::<IpAddr>() {
        params.subject_alt_names.push(SanType::IpAddress(ip));
    }

    let key_pair = KeyPair::generate().map_err(|e| format!("Key generation error: {e}"))?;
    let cert = params
        .self_signed(&key_pair)
        .map_err(|e| format!("Cert sign error: {e}"))?;

    Ok((cert.pem(), key_pair.serialize_pem()))
}

fn build_qr_svg(url: &str) -> String {
    match QrCode::new(url.as_bytes()) {
        Ok(code) => code
            .render::<svg::Color>()
            .min_dimensions(184, 184)
            .quiet_zone(true)
            .dark_color(svg::Color("#131314"))
            .light_color(svg::Color("#ffffff"))
            .build(),
        Err(_) => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_valid_cert_and_qr_for_lan_ip() {
        let (cert, key) = generate_self_signed_cert("192.168.1.42").expect("cert generated");
        assert!(cert.contains("BEGIN CERTIFICATE"));
        assert!(key.contains("BEGIN PRIVATE KEY"));

        let qr = build_qr_svg("https://192.168.1.42:8765");
        assert!(qr.contains("<svg"));
    }

    #[test]
    fn phone_pcm_feeds_voice_engine_meters_and_waveform() {
        let voice = Arc::new(VoiceEngine::new(1.0, 1.0));
        voice.set_phone_mic_mode(true);

        // Feed a 440Hz sine wave simulating incoming mobile PCM frames
        let samples: Vec<f32> = (0..1024)
            .map(|i| (2.0 * std::f32::consts::PI * 440.0 * i as f32 / 48_000.0).sin() * 0.5)
            .collect();
        voice.ingest_phone_pcm(&samples, 48_000);

        let snap = voice.telemetry();
        assert!(snap.mic_active);
        assert!(snap.input_level > 0.4, "expected live phone mic level, got {}", snap.input_level);
        assert!(snap.output_level > 0.4);
        assert!(snap.waveform.iter().any(|&v| v.abs() > 0.1));

        voice.set_phone_mic_mode(false);
        assert!(!voice.telemetry().mic_active);
        assert_eq!(voice.status().input_device_name, None);
    }

    #[test]
    fn disconnect_and_replacement_keep_phone_selected_until_explicit_switch() {
        let voice = VoiceEngine::new(1., 1.);
        let mut session = Session::default();
        voice.set_phone_mic_mode(true);
        session.reset(&voice, true);
        let old = session.id;
        assert!(!voice.telemetry().mic_active);
        voice.ingest_phone_pcm(&[0.5; 128], 48000);
        assert!(voice.telemetry().mic_active);
        session.reset(&voice, true);
        assert!(!voice.telemetry().mic_active);
        voice.ingest_phone_pcm(&[0.5; 128], 48000);
        session.disconnect(&voice, old);
        assert!(session.connected && voice.telemetry().mic_active);
        session.disconnect(&voice, session.id);
        assert!(voice.is_phone_mic_mode());
        assert!(!voice.status().mic_active);
        assert_eq!(voice.telemetry().input_level, 0.);
        assert!(voice.telemetry().waveform.iter().all(|&s| s == 0.));
        voice.set_phone_mic_mode(false);
        session.reset(&voice, true);
        voice.ingest_phone_pcm(&[0.5; 128], 48000);
        assert!(!voice.telemetry().mic_active);
    }

    #[test]
    fn loopback_phone_stream_disconnect_mute_and_reconnect() {
        use futures_util::{SinkExt, StreamExt};
        use tokio_tungstenite::{connect_async, tungstenite::Message as Frame};
        use tokio::time::{sleep, timeout, Duration};

        let voice = Arc::new(VoiceEngine::new(1., 1.));
        let bridge = PhoneMicBridge::new(voice.clone());
        bridge.shared.server_running.store(true, Ordering::Relaxed);
        bridge.rt.block_on(async {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let url = format!("ws://{}/ws", listener.local_addr().unwrap());
            let router = Router::new().route("/ws", get(ws_handler)).with_state(bridge.shared.clone());
            let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
            async fn wait_for(condition: impl Fn() -> bool) {
                timeout(Duration::from_secs(3), async {
                    while !condition() { sleep(Duration::from_millis(10)).await; }
                }).await.expect("phone transition timed out");
            }
            let pcm = || Frame::Binary(vec![64; 2048].into());
            let (mut phone, _) = connect_async(&url).await.unwrap();
            phone.send(Frame::Text(r#"{"type":"hello","device":"Test","sampleRate":44100}"#.into())).await.unwrap();
            wait_for(|| bridge.status().sample_rate == 44100).await;
            assert!(!voice.is_phone_mic_mode());
            phone.send(Frame::Text("route?".into())).await.unwrap();
            let reply = timeout(Duration::from_secs(2), phone.next()).await.unwrap().unwrap().unwrap();
            assert_eq!(reply.into_text().unwrap(), "unselected");
            voice.set_phone_mic_mode(true);
            assert_eq!(phone_route(&voice), "waiting");
            assert!(!voice.telemetry().mic_active);
            phone.send(pcm()).await.unwrap();
            wait_for(|| voice.telemetry().input_level > 0.).await;
            assert_eq!(voice.status().input_sample_rate, 44100);
            phone.send(Frame::Text("route?".into())).await.unwrap();
            let reply = timeout(Duration::from_secs(2), phone.next()).await.unwrap().unwrap().unwrap();
            assert_eq!(reply.into_text().unwrap(), "local");
            voice.set_mic_volume(0.);
            assert_eq!(phone_route(&voice), "zero");
            voice.set_mic_volume(1.);
            voice.set_mic_muted(true);
            assert_eq!(phone_route(&voice), "muted");
            voice.set_mic_muted(false);
            phone.send(Frame::Text(r#"{"type":"mute","muted":true}"#.into())).await.unwrap();
            phone.send(pcm()).await.unwrap();
            wait_for(|| bridge.status().packets_received == 2).await;
            assert!(bridge.status().muted && voice.telemetry().mic_active);
            assert_eq!(voice.telemetry().input_level, 0.);
            phone.close(None).await.unwrap();
            wait_for(|| !bridge.status().connected).await;
            assert!(voice.is_phone_mic_mode() && !voice.telemetry().mic_active);
            let (mut next, _) = connect_async(&url).await.unwrap();
            next.send(pcm()).await.unwrap();
            wait_for(|| voice.telemetry().input_level > 0.).await;
            bridge.stop();
            assert!(!bridge.status().connected && !voice.telemetry().mic_active);
            assert!(voice.is_phone_mic_mode());
            server.abort();
        });
    }

    #[test]
    fn phone_bridge_starts_and_stops_cleanly() {
        let voice = Arc::new(VoiceEngine::new(1.0, 1.0));
        let bridge = PhoneMicBridge::new(voice);
        let started = bridge.start().expect("bridge should start");
        assert!(started.server_running);
        assert!(started.connect_url.starts_with("https://"));
        assert!(started.qr_svg.contains("<svg"));

        let stopped = bridge.stop();
        assert!(!stopped.server_running);
    }
}
