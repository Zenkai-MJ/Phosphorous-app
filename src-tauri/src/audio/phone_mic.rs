use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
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
struct MobileHello {
    #[serde(rename = "type")]
    msg_type: String,
    device: Option<String>,
    sample_rate: Option<u32>,
}

struct BridgeRuntime {
    https_handle: Handle,
    usb_handle: Handle,
}

struct SharedBridgeState {
    voice: Arc<VoiceEngine>,
    server_running: AtomicBool,
    connected: AtomicBool,
    sample_rate: AtomicU32,
    packets_received: AtomicU64,
    device_name: Mutex<Option<String>>,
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
            connected: AtomicBool::new(false),
            sample_rate: AtomicU32::new(48_000),
            packets_received: AtomicU64::new(0),
            device_name: Mutex::new(None),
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
        self.shared.connected.store(false, Ordering::Relaxed);
        self.shared.packets_received.store(0, Ordering::Relaxed);
        *self.shared.device_name.lock() = None;
        self.shared.voice.set_phone_mic_mode(false, None);
        self.status()
    }

    pub fn status(&self) -> PhoneMicStatus {
        let ip = self.shared.local_ip.lock().clone();
        let https_port = self.shared.https_port.load(Ordering::Relaxed) as u16;
        let usb_port = self.shared.usb_port.load(Ordering::Relaxed) as u16;
        PhoneMicStatus {
            server_running: self.shared.server_running.load(Ordering::Relaxed),
            connected: self.shared.connected.load(Ordering::Relaxed),
            active_as_mic: self.shared.voice.is_phone_mic_mode(),
            device_name: self.shared.device_name.lock().clone(),
            sample_rate: self.shared.sample_rate.load(Ordering::Relaxed),
            packets_received: self.shared.packets_received.load(Ordering::Relaxed),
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
    Html(MOBILE_HTML)
}

async fn ws_handler(
    ws: WebSocketUpgrade,
    State(state): State<Arc<SharedBridgeState>>,
) -> impl IntoResponse {
    ws.on_upgrade(move |socket| handle_phone_socket(socket, state))
}

async fn handle_phone_socket(mut socket: WebSocket, state: Arc<SharedBridgeState>) {
    state.connected.store(true, Ordering::Relaxed);
    state.packets_received.store(0, Ordering::Relaxed);
    *state.device_name.lock() = Some("Phone".to_string());
    state
        .voice
        .set_phone_mic_mode(true, Some("Phone Mic".to_string()));

    let mut current_rate: u32 = 48_000;
    let mut f32_buf: Vec<f32> = Vec::with_capacity(2048);

    while let Some(Ok(msg)) = socket.recv().await {
        match msg {
            Message::Text(text) => {
                if let Ok(hello) = serde_json::from_str::<MobileHello>(&text) {
                    if hello.msg_type == "hello" {
                        if let Some(rate) = hello.sample_rate {
                            current_rate = rate.clamp(8_000, 96_000);
                            state.sample_rate.store(current_rate, Ordering::Relaxed);
                        }
                        if let Some(dev) = hello.device {
                            let label = format!("{dev} (Phone Mic)");
                            *state.device_name.lock() = Some(dev);
                            state.voice.set_phone_mic_mode(true, Some(label));
                        }
                        state.voice.set_phone_sample_rate(current_rate);
                    }
                }
            }
            Message::Binary(bytes) => {
                if bytes.len() < 2 {
                    continue;
                }
                f32_buf.clear();
                for chunk in bytes.chunks_exact(2) {
                    let s = i16::from_le_bytes([chunk[0], chunk[1]]);
                    f32_buf.push(s as f32 / 32768.0);
                }
                state.packets_received.fetch_add(1, Ordering::Relaxed);
                state.voice.ingest_phone_pcm(&f32_buf, current_rate);
            }
            Message::Close(_) => break,
            _ => {}
        }
    }

    state.connected.store(false, Ordering::Relaxed);
    *state.device_name.lock() = None;
    state.voice.set_phone_mic_mode(false, None);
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
        voice.set_phone_mic_mode(true, Some("Test Phone".into()));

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

        voice.set_phone_mic_mode(false, None);
        assert!(!voice.telemetry().mic_active);
        assert_eq!(voice.status().input_device_name, None);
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
