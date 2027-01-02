//! Peer Discovery & Encrypted Read-Only Telemetry Mesh (Phase 1).
//!
//! - LAN discovery via Bonjour / mDNS (`_ostatmenus._tcp.local.`)
//! - Remote connectivity via Tailscale / WireGuard / manual `host:port`
//! - Pairing via time-limited 6-digit PIN + QR URI (`ostatmenus://pair?...`)
//! - Transport security: X25519 ephemeral forward-secret handshake + static X25519 mutual auth + ChaCha20-Poly1305 AEAD
//! - Strictly read-only telemetry streaming (pull / on-demand subscribe, 0 idle overhead)

use std::collections::HashMap;
use std::fs;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{ChaCha20Poly1305, Key, Nonce};
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use x25519_dalek::{PublicKey, StaticSecret};

use crate::devices::{sample_devices, DeviceSnapshot};
use crate::{TelemetryHistory, TelemetrySnapshot};

pub const DEFAULT_PEER_PORT: u16 = 47821;
pub const BONJOUR_SERVICE_TYPE: &str = "_ostatmenus._tcp";
pub const PROTOCOL_VERSION: u32 = 1;
const MAX_FRAME_BYTES: usize = 8 * 1024 * 1024;
const PAIRING_TTL_SECS: u64 = 120;
const PAIRING_MAX_ATTEMPTS: u32 = 5;

type HmacSha256 = Hmac<Sha256>;

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn random_bytes<const N: usize>() -> Result<[u8; N], String> {
    let mut buf = [0u8; N];
    getrandom::getrandom(&mut buf).map_err(|e| format!("CSPRNG error: {e}"))?;
    Ok(buf)
}

fn hex_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

fn hex_decode_32(s: &str) -> Result<[u8; 32], String> {
    let s = s.trim();
    if s.len() != 64 {
        return Err("expected 64 hex chars for 32-byte key".to_string());
    }
    let mut out = [0u8; 32];
    for i in 0..32 {
        out[i] = u8::from_str_radix(&s[i * 2..i * 2 + 2], 16)
            .map_err(|_| "invalid hex key".to_string())?;
    }
    Ok(out)
}

pub fn default_storage_dir() -> PathBuf {
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
        if !xdg.is_empty() {
            return PathBuf::from(xdg).join("ostatmenus");
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        if !home.is_empty() {
            return PathBuf::from(home).join(".config").join("ostatmenus");
        }
    }
    if let Ok(appdata) = std::env::var("APPDATA") {
        if !appdata.is_empty() {
            return PathBuf::from(appdata).join("ostatmenus");
        }
    }
    std::env::temp_dir().join("ostatmenus")
}

pub fn current_os_tag() -> &'static str {
    if cfg!(target_os = "macos") {
        "macos"
    } else if cfg!(target_os = "ios") {
        "ios"
    } else if cfg!(target_os = "tvos") {
        "tvos"
    } else if cfg!(target_os = "visionos") {
        "visionos"
    } else if cfg!(target_os = "watchos") {
        "watchos"
    } else if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "android") {
        "android"
    } else if cfg!(target_os = "linux") {
        "linux"
    } else {
        "unknown"
    }
}

pub fn current_arch_tag() -> &'static str {
    std::env::consts::ARCH
}

pub fn default_device_name() -> String {
    #[cfg(target_os = "macos")]
    {
        if let Ok(out) = std::process::Command::new("/usr/sbin/scutil")
            .args(["--get", "ComputerName"])
            .output()
        {
            if out.status.success() {
                let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !s.is_empty() {
                    return s;
                }
            }
        }
    }
    if let Ok(h) = std::env::var("HOSTNAME").or_else(|_| std::env::var("COMPUTERNAME")) {
        let s = h.trim().to_string();
        if !s.is_empty() {
            return s;
        }
    }
    #[cfg(unix)]
    {
        let mut buf = [0u8; 128];
        let rc = unsafe { libc::gethostname(buf.as_mut_ptr() as *mut libc::c_char, buf.len()) };
        if rc == 0 {
            let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
            let s = String::from_utf8_lossy(&buf[..end])
                .trim()
                .trim_end_matches(".local")
                .to_string();
            if !s.is_empty() {
                return s;
            }
        }
    }
    "OpenStatMenus Host".to_string()
}

pub fn local_lan_ipv4_hint() -> String {
    // UDP connect trick (no packets sent) to discover preferred outbound LAN IPv4
    if let Ok(sock) = std::net::UdpSocket::bind("0.0.0.0:0") {
        if sock.connect("1.1.1.1:80").is_ok() {
            if let Ok(addr) = sock.local_addr() {
                let ip = addr.ip().to_string();
                if !ip.starts_with("127.") && ip != "0.0.0.0" {
                    return ip;
                }
            }
        }
    }
    "127.0.0.1".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PeerHostInfo {
    pub id: String,
    pub name: String,
    pub os: String,
    pub arch: String,
    pub version: String,
    pub fingerprint: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PeerIdentity {
    pub id: String,
    pub name: String,
    pub os: String,
    pub arch: String,
    pub secret_hex: String,
    pub pubkey_hex: String,
    pub fingerprint: String,
}

impl PeerIdentity {
    pub fn load_or_create(storage_dir: &Path, preferred_name: Option<&str>) -> Result<Self, String> {
        let path = storage_dir.join("peer_identity.json");
        if let Ok(raw) = fs::read_to_string(&path) {
            if let Ok(mut id) = serde_json::from_str::<PeerIdentity>(&raw) {
                if let Some(name) = preferred_name {
                    let trimmed = name.trim();
                    if !trimmed.is_empty() && id.name != trimmed {
                        id.name = trimmed.to_string();
                        let _ = id.save(storage_dir);
                    }
                }
                return Ok(id);
            }
        }

        let sk_bytes = random_bytes::<32>()?;
        let sk = StaticSecret::from(sk_bytes);
        let pk = PublicKey::from(&sk);
        let pk_bytes = pk.as_bytes();
        let digest = Sha256::digest(pk_bytes);
        let id_hex = hex_encode(&digest[..8]);
        let fp_hex = hex_encode(&digest[8..14]);
        let name = preferred_name
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(default_device_name);

        let ident = Self {
            id: id_hex,
            name,
            os: current_os_tag().to_string(),
            arch: current_arch_tag().to_string(),
            secret_hex: hex_encode(&sk_bytes),
            pubkey_hex: hex_encode(pk_bytes),
            fingerprint: fp_hex,
        };
        ident.save(storage_dir)?;
        Ok(ident)
    }

    fn save(&self, storage_dir: &Path) -> Result<(), String> {
        fs::create_dir_all(storage_dir).map_err(|e| format!("create storage dir: {e}"))?;
        let path = storage_dir.join("peer_identity.json");
        let body = serde_json::to_string_pretty(self).map_err(|e| format!("serialize id: {e}"))?;
        fs::write(&path, body).map_err(|e| format!("write peer_identity.json: {e}"))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
        }
        Ok(())
    }

    pub fn static_secret(&self) -> Result<StaticSecret, String> {
        Ok(StaticSecret::from(hex_decode_32(&self.secret_hex)?))
    }

    pub fn host_info(&self) -> PeerHostInfo {
        PeerHostInfo {
            id: self.id.clone(),
            name: self.name.clone(),
            os: self.os.clone(),
            arch: self.arch.clone(),
            version: env!("CARGO_PKG_VERSION").to_string(),
            fingerprint: self.fingerprint.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PairedPeer {
    pub id: String,
    pub name: String,
    pub os: String,
    pub arch: String,
    pub pubkey_hex: String,
    pub fingerprint: String,
    pub last_host: String,
    pub last_port: u16,
    pub paired_at_unix: u64,
    pub last_seen_unix: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PeerTrustStore {
    pub peers: Vec<PairedPeer>,
}

impl PeerTrustStore {
    pub fn load(storage_dir: &Path) -> Self {
        let path = storage_dir.join("paired_peers.json");
        fs::read_to_string(&path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, storage_dir: &Path) -> Result<(), String> {
        fs::create_dir_all(storage_dir).map_err(|e| format!("create storage dir: {e}"))?;
        let path = storage_dir.join("paired_peers.json");
        let body =
            serde_json::to_string_pretty(self).map_err(|e| format!("serialize trust store: {e}"))?;
        fs::write(&path, body).map_err(|e| format!("write paired_peers.json: {e}"))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
        }
        Ok(())
    }

    pub fn upsert(&mut self, peer: PairedPeer) {
        if let Some(existing) = self.peers.iter_mut().find(|p| p.id == peer.id) {
            *existing = peer;
        } else {
            self.peers.push(peer);
        }
    }

    pub fn get(&self, id: &str) -> Option<&PairedPeer> {
        self.peers.iter().find(|p| p.id == id)
    }

    pub fn find_by_id_or_name(&self, query: &str) -> Option<&PairedPeer> {
        let q = query.trim().to_lowercase();
        self.peers
            .iter()
            .find(|p| p.id.to_lowercase() == q || p.name.to_lowercase() == q)
    }

    pub fn revoke(&mut self, id: &str) -> bool {
        let before = self.peers.len();
        self.peers.retain(|p| p.id != id);
        self.peers.len() < before
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PairingTicket {
    pub pin: String,
    pub expires_in_secs: u64,
    pub qr_uri: String,
    pub host_hint: String,
    pub port: u16,
    pub device_id: String,
    pub fingerprint: String,
}

#[derive(Debug, Clone)]
struct PairingWindow {
    pin: String,
    expires_at: Instant,
    failed_attempts: u32,
}

impl PairingWindow {
    fn generate() -> Result<Self, String> {
        let bytes = random_bytes::<4>()?;
        let val = u32::from_be_bytes(bytes) % 1_000_000;
        Ok(Self {
            pin: format!("{val:06}"),
            expires_at: Instant::now() + Duration::from_secs(PAIRING_TTL_SECS),
            failed_attempts: 0,
        })
    }

    fn is_active(&self) -> bool {
        Instant::now() < self.expires_at && self.failed_attempts < PAIRING_MAX_ATTEMPTS
    }

    fn remaining_secs(&self) -> u64 {
        self.expires_at
            .saturating_duration_since(Instant::now())
            .as_secs()
    }

    fn to_ticket(&self, ident: &PeerIdentity, port: u16) -> PairingTicket {
        let host_hint = local_lan_ipv4_hint();
        let qr_uri = format!(
            "ostatmenus://pair?host={}&port={}&id={}&fp={}&pin={}",
            host_hint, port, ident.id, ident.fingerprint, self.pin
        );
        PairingTicket {
            pin: self.pin.clone(),
            expires_in_secs: self.remaining_secs(),
            qr_uri,
            host_hint,
            port,
            device_id: ident.id.clone(),
            fingerprint: ident.fingerprint.clone(),
        }
    }
}

// ---------------------------------------------------------------------------
// Wire Protocol & Encrypted Channel (X25519 + ChaCha20-Poly1305)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ClientHello {
    protocol: u32,
    client_id: String,
    eph_pubkey_hex: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ServerHello {
    protocol: u32,
    server_id: String,
    eph_pubkey_hex: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "auth", rename_all = "snake_case")]
enum AuthRequest {
    Pair {
        pin_mac_hex: String,
        client_pubkey_hex: String,
        client_name: String,
        client_os: String,
        client_arch: String,
    },
    Paired {
        key_mac_hex: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
enum AuthResponse {
    Ok {
        server_pubkey_hex: String,
        host: PeerHostInfo,
    },
    Err {
        message: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
enum PeerRequest {
    Subscribe {
        #[serde(default = "default_interval_ms")]
        interval_ms: u64,
    },
    GetSnapshot,
    GetDevices,
    Ping,
}

fn default_interval_ms() -> u64 {
    1000
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PeerHistorySummary {
    pub cpu: Vec<(f64, f64)>,
    pub memory_pressure: Vec<f64>,
    pub network: Vec<(f64, f64)>,
    pub disk_io: Vec<(f64, f64)>,
}

impl PeerHistorySummary {
    pub fn from_history(h: &TelemetryHistory) -> Self {
        Self {
            cpu: h.cpu.iter().copied().collect(),
            memory_pressure: h.memory_pressure.iter().copied().collect(),
            network: h.network.iter().copied().collect(),
            disk_io: h.disk_io.iter().copied().collect(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
enum PeerResponse {
    Snapshot {
        host: PeerHostInfo,
        snapshot: Box<TelemetrySnapshot>,
        history: PeerHistorySummary,
    },
    Devices {
        devices: Box<DeviceSnapshot>,
    },
    Pong {
        server_unix: u64,
    },
    Error {
        message: String,
    },
}

fn write_raw_frame(stream: &mut TcpStream, payload: &[u8]) -> Result<(), String> {
    if payload.len() > MAX_FRAME_BYTES {
        return Err("frame exceeds max size".to_string());
    }
    let len = (payload.len() as u32).to_be_bytes();
    stream
        .write_all(&len)
        .and_then(|_| stream.write_all(payload))
        .and_then(|_| stream.flush())
        .map_err(|e| format!("tcp write: {e}"))
}

fn read_raw_frame(stream: &mut TcpStream) -> Result<Vec<u8>, String> {
    let mut len_buf = [0u8; 4];
    stream
        .read_exact(&mut len_buf)
        .map_err(|e| format!("tcp read len: {e}"))?;
    let len = u32::from_be_bytes(len_buf) as usize;
    if len == 0 || len > MAX_FRAME_BYTES {
        return Err(format!("invalid frame length {len}"));
    }
    let mut buf = vec![0u8; len];
    stream
        .read_exact(&mut buf)
        .map_err(|e| format!("tcp read body: {e}"))?;
    Ok(buf)
}

fn compute_transcript(
    client_eph: &[u8; 32],
    server_eph: &[u8; 32],
    client_id: &str,
    server_id: &str,
) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(b"ostat-peer-v1");
    h.update(client_eph);
    h.update(server_eph);
    h.update(client_id.as_bytes());
    h.update(server_id.as_bytes());
    h.finalize().into()
}

fn derive_directional_keys(shared: &[u8; 32], transcript: &[u8; 32]) -> ([u8; 32], [u8; 32]) {
    let mut c2s = Sha256::new();
    c2s.update(shared);
    c2s.update(transcript);
    c2s.update(b"c2s");
    let k_c2s: [u8; 32] = c2s.finalize().into();

    let mut s2c = Sha256::new();
    s2c.update(shared);
    s2c.update(transcript);
    s2c.update(b"s2c");
    let k_s2c: [u8; 32] = s2c.finalize().into();

    (k_c2s, k_s2c)
}

fn make_nonce(counter: u64) -> [u8; 12] {
    let mut n = [0u8; 12];
    n[4..12].copy_from_slice(&counter.to_be_bytes());
    n
}

fn compute_hmac_hex(key: &[u8], msg: &[u8]) -> Result<String, String> {
    let mut mac = <HmacSha256 as Mac>::new_from_slice(key).map_err(|e| format!("hmac init: {e}"))?;
    mac.update(msg);
    Ok(hex_encode(&mac.finalize().into_bytes()))
}

fn verify_hmac_hex(key: &[u8], msg: &[u8], expected_hex: &str) -> bool {
    let Ok(expected) = hex_decode_32(expected_hex) else {
        return false;
    };
    let Ok(mut mac) = <HmacSha256 as Mac>::new_from_slice(key) else {
        return false;
    };
    mac.update(msg);
    mac.verify_slice(&expected).is_ok()
}

struct EncryptedChannel {
    stream: TcpStream,
    send_cipher: ChaCha20Poly1305,
    recv_cipher: ChaCha20Poly1305,
    send_nonce: u64,
    recv_nonce: u64,
    transcript: [u8; 32],
}

impl EncryptedChannel {
    fn from_keys(
        stream: TcpStream,
        send_key: [u8; 32],
        recv_key: [u8; 32],
        transcript: [u8; 32],
    ) -> Self {
        Self {
            stream,
            send_cipher: ChaCha20Poly1305::new(Key::from_slice(&send_key)),
            recv_cipher: ChaCha20Poly1305::new(Key::from_slice(&recv_key)),
            send_nonce: 0,
            recv_nonce: 0,
            transcript,
        }
    }

    fn send_json<T: Serialize>(&mut self, msg: &T) -> Result<(), String> {
        let plain = serde_json::to_vec(msg).map_err(|e| format!("json encode: {e}"))?;
        let nonce_bytes = make_nonce(self.send_nonce);
        self.send_nonce = self.send_nonce.checked_add(1).ok_or("nonce overflow")?;
        let ct = self
            .send_cipher
            .encrypt(Nonce::from_slice(&nonce_bytes), plain.as_ref())
            .map_err(|_| "aead encrypt failed".to_string())?;
        write_raw_frame(&mut self.stream, &ct)
    }

    fn recv_bytes(&mut self) -> Result<Vec<u8>, String> {
        let ct = read_raw_frame(&mut self.stream)?;
        let nonce_bytes = make_nonce(self.recv_nonce);
        self.recv_nonce = self.recv_nonce.checked_add(1).ok_or("nonce overflow")?;
        self.recv_cipher
            .decrypt(Nonce::from_slice(&nonce_bytes), ct.as_ref())
            .map_err(|_| "aead decrypt/auth failed".to_string())
    }

    fn recv_json<T: for<'de> Deserialize<'de>>(&mut self) -> Result<T, String> {
        let plain = self.recv_bytes()?;
        serde_json::from_slice(&plain).map_err(|e| format!("json decode: {e}"))
    }
}

fn client_handshake(
    mut stream: TcpStream,
    ident: &PeerIdentity,
) -> Result<(EncryptedChannel, String), String> {
    let eph_sk = StaticSecret::from(random_bytes::<32>()?);
    let eph_pk = PublicKey::from(&eph_sk);
    let hello = ClientHello {
        protocol: PROTOCOL_VERSION,
        client_id: ident.id.clone(),
        eph_pubkey_hex: hex_encode(eph_pk.as_bytes()),
    };
    let hello_bytes = serde_json::to_vec(&hello).map_err(|e| format!("hello encode: {e}"))?;
    write_raw_frame(&mut stream, &hello_bytes)?;

    let s_bytes = read_raw_frame(&mut stream)?;
    let s_hello: ServerHello =
        serde_json::from_slice(&s_bytes).map_err(|e| format!("server hello decode: {e}"))?;
    if s_hello.protocol != PROTOCOL_VERSION {
        return Err(format!("unsupported peer protocol v{}", s_hello.protocol));
    }
    let s_eph_bytes = hex_decode_32(&s_hello.eph_pubkey_hex)?;
    let s_eph_pk = PublicKey::from(s_eph_bytes);
    let shared = eph_sk.diffie_hellman(&s_eph_pk);
    let transcript = compute_transcript(
        eph_pk.as_bytes(),
        &s_eph_bytes,
        &ident.id,
        &s_hello.server_id,
    );
    let (k_c2s, k_s2c) = derive_directional_keys(shared.as_bytes(), &transcript);
    let ch = EncryptedChannel::from_keys(stream, k_c2s, k_s2c, transcript);
    Ok((ch, s_hello.server_id))
}

fn server_handshake(
    mut stream: TcpStream,
    ident: &PeerIdentity,
) -> Result<(EncryptedChannel, String), String> {
    let c_bytes = read_raw_frame(&mut stream)?;
    let c_hello: ClientHello =
        serde_json::from_slice(&c_bytes).map_err(|e| format!("client hello decode: {e}"))?;
    if c_hello.protocol != PROTOCOL_VERSION {
        return Err(format!("unsupported client protocol v{}", c_hello.protocol));
    }
    let c_eph_bytes = hex_decode_32(&c_hello.eph_pubkey_hex)?;
    let c_eph_pk = PublicKey::from(c_eph_bytes);

    let eph_sk = StaticSecret::from(random_bytes::<32>()?);
    let eph_pk = PublicKey::from(&eph_sk);
    let s_hello = ServerHello {
        protocol: PROTOCOL_VERSION,
        server_id: ident.id.clone(),
        eph_pubkey_hex: hex_encode(eph_pk.as_bytes()),
    };
    let s_bytes = serde_json::to_vec(&s_hello).map_err(|e| format!("server hello encode: {e}"))?;
    write_raw_frame(&mut stream, &s_bytes)?;

    let shared = eph_sk.diffie_hellman(&c_eph_pk);
    let transcript = compute_transcript(
        &c_eph_bytes,
        eph_pk.as_bytes(),
        &c_hello.client_id,
        &ident.id,
    );
    let (k_c2s, k_s2c) = derive_directional_keys(shared.as_bytes(), &transcript);
    let ch = EncryptedChannel::from_keys(stream, k_s2c, k_c2s, transcript);
    Ok((ch, c_hello.client_id))
}

// ---------------------------------------------------------------------------
// Native macOS Bonjour Advertiser (DNSServiceRegister via libSystem.B.dylib)
// ---------------------------------------------------------------------------

#[cfg(target_os = "macos")]
mod bonjour_macos {
    use std::ffi::{c_char, c_void, CString};
    use std::ptr;

    use super::{PeerIdentity, BONJOUR_SERVICE_TYPE};

    type DNSServiceRef = *mut c_void;

    #[link(name = "System")]
    extern "C" {
        fn DNSServiceRegister(
            sd_ref: *mut DNSServiceRef,
            flags: u32,
            interface_index: u32,
            name: *const c_char,
            regtype: *const c_char,
            domain: *const c_char,
            host: *const c_char,
            port: u16,
            txt_len: u16,
            txt_record: *const u8,
            call_back: *const c_void,
            context: *mut c_void,
        ) -> i32;
        fn DNSServiceRefDeallocate(sd_ref: DNSServiceRef);
    }

    pub struct BonjourHandle {
        sd_ref: DNSServiceRef,
    }

    // DNSServiceRef is only deallocated on Drop; never shared concurrently.
    unsafe impl Send for BonjourHandle {}
    unsafe impl Sync for BonjourHandle {}

    fn build_txt_record(entries: &[(&str, &str)]) -> Vec<u8> {
        let mut buf = Vec::new();
        for (k, v) in entries {
            let item = format!("{k}={v}");
            let bytes = item.as_bytes();
            let len = bytes.len().min(255);
            buf.push(len as u8);
            buf.extend_from_slice(&bytes[..len]);
        }
        buf
    }

    impl BonjourHandle {
        pub fn register(ident: &PeerIdentity, port: u16) -> Option<Self> {
            let name_c = CString::new(ident.name.as_str()).ok()?;
            let regtype_c = CString::new(BONJOUR_SERVICE_TYPE).ok()?;
            let txt = build_txt_record(&[
                ("v", "1"),
                ("id", &ident.id),
                ("name", &ident.name),
                ("os", &ident.os),
                ("arch", &ident.arch),
                ("fp", &ident.fingerprint),
            ]);
            let mut sd_ref: DNSServiceRef = ptr::null_mut();
            let err = unsafe {
                DNSServiceRegister(
                    &mut sd_ref,
                    0,
                    0,
                    name_c.as_ptr(),
                    regtype_c.as_ptr(),
                    ptr::null(),
                    ptr::null(),
                    port.to_be(),
                    txt.len() as u16,
                    txt.as_ptr(),
                    ptr::null(),
                    ptr::null_mut(),
                )
            };
            if err == 0 && !sd_ref.is_null() {
                Some(Self { sd_ref })
            } else {
                None
            }
        }
    }

    impl Drop for BonjourHandle {
        fn drop(&mut self) {
            if !self.sd_ref.is_null() {
                unsafe { DNSServiceRefDeallocate(self.sd_ref) };
                self.sd_ref = ptr::null_mut();
            }
        }
    }
}

#[cfg(not(target_os = "macos"))]
mod bonjour_macos {
    use super::PeerIdentity;

    pub struct BonjourHandle;

    impl BonjourHandle {
        pub fn register(_ident: &PeerIdentity, _port: u16) -> Option<Self> {
            None
        }
    }
}

// ---------------------------------------------------------------------------
// Peer Server (Host side — runs in background thread, strictly read-only)
// ---------------------------------------------------------------------------

struct LatestPeerFrame {
    snapshot: Option<TelemetrySnapshot>,
    history: PeerHistorySummary,
}

struct ServerShared {
    storage_dir: PathBuf,
    ident: PeerIdentity,
    trust_store: Mutex<PeerTrustStore>,
    pairing: Mutex<Option<PairingWindow>>,
    latest: RwLock<LatestPeerFrame>,
    stop: AtomicBool,
    connected_clients: AtomicUsize,
}

pub struct PeerServer {
    shared: Arc<ServerShared>,
    bound_port: u16,
    _bonjour: Option<bonjour_macos::BonjourHandle>,
    accept_thread: Option<JoinHandle<()>>,
}

impl PeerServer {
    pub fn start(
        storage_dir: PathBuf,
        device_name: Option<&str>,
        preferred_port: u16,
        advertise_bonjour: bool,
    ) -> Result<Self, String> {
        let ident = PeerIdentity::load_or_create(&storage_dir, device_name)?;
        let trust_store = PeerTrustStore::load(&storage_dir);

        let listener = TcpListener::bind(("0.0.0.0", preferred_port))
            .or_else(|_| TcpListener::bind(("0.0.0.0", 0)))
            .map_err(|e| format!("bind peer listener: {e}"))?;
        let bound_port = listener
            .local_addr()
            .map_err(|e| format!("local_addr: {e}"))?
            .port();
        listener
            .set_nonblocking(true)
            .map_err(|e| format!("set_nonblocking: {e}"))?;

        let bonjour = if advertise_bonjour {
            bonjour_macos::BonjourHandle::register(&ident, bound_port)
        } else {
            None
        };

        let shared = Arc::new(ServerShared {
            storage_dir,
            ident,
            trust_store: Mutex::new(trust_store),
            pairing: Mutex::new(None),
            latest: RwLock::new(LatestPeerFrame {
                snapshot: None,
                history: PeerHistorySummary::default(),
            }),
            stop: AtomicBool::new(false),
            connected_clients: AtomicUsize::new(0),
        });

        let s_clone = Arc::clone(&shared);
        let accept_thread = thread::Builder::new()
            .name("ostat-peer-server".to_string())
            .spawn(move || {
                while !s_clone.stop.load(Ordering::Relaxed) {
                    match listener.accept() {
                        Ok((stream, addr)) => {
                            let st = Arc::clone(&s_clone);
                            let _ = thread::Builder::new()
                                .name("ostat-peer-conn".to_string())
                                .spawn(move || handle_server_conn(st, stream, addr));
                        }
                        Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                            thread::sleep(Duration::from_millis(80));
                        }
                        Err(_) => {
                            thread::sleep(Duration::from_millis(150));
                        }
                    }
                }
            })
            .map_err(|e| format!("spawn peer server: {e}"))?;

        Ok(Self {
            shared,
            bound_port,
            _bonjour: bonjour,
            accept_thread: Some(accept_thread),
        })
    }

    pub fn bound_port(&self) -> u16 {
        self.bound_port
    }

    pub fn identity(&self) -> &PeerIdentity {
        &self.shared.ident
    }

    pub fn connected_clients(&self) -> usize {
        self.shared.connected_clients.load(Ordering::Relaxed)
    }

    pub fn update_telemetry(&self, snapshot: &TelemetrySnapshot, history: &TelemetryHistory) {
        if let Ok(mut guard) = self.shared.latest.write() {
            guard.snapshot = Some(snapshot.clone());
            guard.history = PeerHistorySummary::from_history(history);
        }
    }

    pub fn start_pairing(&self) -> Result<PairingTicket, String> {
        let win = PairingWindow::generate()?;
        let ticket = win.to_ticket(&self.shared.ident, self.bound_port);
        if let Ok(mut guard) = self.shared.pairing.lock() {
            *guard = Some(win);
        }
        Ok(ticket)
    }

    pub fn active_pairing(&self) -> Option<PairingTicket> {
        let mut guard = self.shared.pairing.lock().ok()?;
        if let Some(win) = guard.as_ref() {
            if win.is_active() {
                return Some(win.to_ticket(&self.shared.ident, self.bound_port));
            }
        }
        *guard = None;
        None
    }

    pub fn cancel_pairing(&self) {
        if let Ok(mut guard) = self.shared.pairing.lock() {
            *guard = None;
        }
    }

    pub fn paired_peers(&self) -> Vec<PairedPeer> {
        self.shared
            .trust_store
            .lock()
            .map(|ts| ts.peers.clone())
            .unwrap_or_default()
    }

    pub fn revoke_peer(&self, peer_id: &str) -> bool {
        if let Ok(mut ts) = self.shared.trust_store.lock() {
            let removed = ts.revoke(peer_id);
            if removed {
                let _ = ts.save(&self.shared.storage_dir);
            }
            removed
        } else {
            false
        }
    }

    pub fn stop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
        if let Some(h) = self.accept_thread.take() {
            let _ = h.join();
        }
    }
}

impl Drop for PeerServer {
    fn drop(&mut self) {
        self.stop();
    }
}

fn handle_server_conn(shared: Arc<ServerShared>, stream: TcpStream, peer_addr: SocketAddr) {
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(10)));
    let _ = stream.set_nodelay(true);

    let Ok((mut ch, client_id)) = server_handshake(stream, &shared.ident) else {
        return;
    };

    let Ok(auth_req) = ch.recv_json::<AuthRequest>() else {
        return;
    };

    let authed = match auth_req {
        AuthRequest::Pair {
            pin_mac_hex,
            client_pubkey_hex,
            client_name,
            client_os,
            client_arch,
        } => {
            let mut ok = false;
            let mut err_msg = "Pairing is not active on this host".to_string();
            if let Ok(mut p_guard) = shared.pairing.lock() {
                if let Some(win) = p_guard.as_mut() {
                    if !win.is_active() {
                        *p_guard = None;
                        err_msg = "Pairing PIN expired or locked out".to_string();
                    } else if verify_hmac_hex(win.pin.as_bytes(), &ch.transcript, &pin_mac_hex) {
                        if let Ok(pk_bytes) = hex_decode_32(&client_pubkey_hex) {
                            let digest = Sha256::digest(pk_bytes);
                            let fp = hex_encode(&digest[8..14]);
                            let now = unix_now();
                            let peer = PairedPeer {
                                id: client_id.clone(),
                                name: client_name,
                                os: client_os,
                                arch: client_arch,
                                pubkey_hex: client_pubkey_hex,
                                fingerprint: fp,
                                last_host: peer_addr.ip().to_string(),
                                last_port: DEFAULT_PEER_PORT,
                                paired_at_unix: now,
                                last_seen_unix: now,
                            };
                            if let Ok(mut ts) = shared.trust_store.lock() {
                                ts.upsert(peer);
                                let _ = ts.save(&shared.storage_dir);
                            }
                            *p_guard = None;
                            ok = true;
                        } else {
                            err_msg = "Invalid client public key".to_string();
                        }
                    } else {
                        win.failed_attempts += 1;
                        let left = PAIRING_MAX_ATTEMPTS.saturating_sub(win.failed_attempts);
                        if left == 0 {
                            *p_guard = None;
                            err_msg = "Too many invalid PIN attempts — pairing cancelled".to_string();
                        } else {
                            err_msg = format!("Invalid pairing PIN ({left} attempts remaining)");
                        }
                    }
                }
            }
            if ok {
                let _ = ch.send_json(&AuthResponse::Ok {
                    server_pubkey_hex: shared.ident.pubkey_hex.clone(),
                    host: shared.ident.host_info(),
                });
                true
            } else {
                let _ = ch.send_json(&AuthResponse::Err { message: err_msg });
                false
            }
        }
        AuthRequest::Paired { key_mac_hex } => {
            let peer_pk_hex = shared
                .trust_store
                .lock()
                .ok()
                .and_then(|ts| ts.get(&client_id).map(|p| p.pubkey_hex.clone()));

            let verified = (|| -> Result<bool, String> {
                let pk_hex = peer_pk_hex.ok_or("unpaired client")?;
                let client_pk = PublicKey::from(hex_decode_32(&pk_hex)?);
                let server_sk = shared.ident.static_secret()?;
                let static_shared = server_sk.diffie_hellman(&client_pk);
                Ok(verify_hmac_hex(
                    static_shared.as_bytes(),
                    &ch.transcript,
                    &key_mac_hex,
                ))
            })()
            .unwrap_or(false);

            if verified {
                if let Ok(mut ts) = shared.trust_store.lock() {
                    if let Some(p) = ts.peers.iter_mut().find(|p| p.id == client_id) {
                        p.last_seen_unix = unix_now();
                        p.last_host = peer_addr.ip().to_string();
                    }
                    let _ = ts.save(&shared.storage_dir);
                }
                let _ = ch.send_json(&AuthResponse::Ok {
                    server_pubkey_hex: shared.ident.pubkey_hex.clone(),
                    host: shared.ident.host_info(),
                });
                true
            } else {
                let _ = ch.send_json(&AuthResponse::Err {
                    message: "Authentication failed — device is not paired or was revoked"
                        .to_string(),
                });
                false
            }
        }
    };

    if !authed {
        return;
    }

    shared.connected_clients.fetch_add(1, Ordering::Relaxed);
    let _guard = ClientCountGuard {
        counter: &shared.connected_clients,
    };

    // Authenticated read-only command loop
    let _ = ch.stream.set_read_timeout(Some(Duration::from_secs(30)));
    while !shared.stop.load(Ordering::Relaxed) {
        let raw_bytes = match ch.recv_bytes() {
            Ok(b) => b,
            Err(_) => break,
        };
        let req: PeerRequest = match serde_json::from_slice(&raw_bytes) {
            Ok(r) => r,
            Err(_) => {
                if ch
                    .send_json(&PeerResponse::Error {
                        message: "read-only peer: unsupported or malformed operation".to_string(),
                    })
                    .is_err()
                {
                    break;
                }
                continue;
            }
        };

        match req {
            PeerRequest::Ping => {
                if ch
                    .send_json(&PeerResponse::Pong {
                        server_unix: unix_now(),
                    })
                    .is_err()
                {
                    break;
                }
            }
            PeerRequest::GetSnapshot => {
                if !send_latest_snapshot(&shared, &mut ch) {
                    break;
                }
            }
            PeerRequest::GetDevices => {
                let dev = sample_devices();
                if ch
                    .send_json(&PeerResponse::Devices {
                        devices: Box::new(dev),
                    })
                    .is_err()
                {
                    break;
                }
            }
            PeerRequest::Subscribe { interval_ms } => {
                let step = Duration::from_millis(interval_ms.clamp(500, 10_000));
                while !shared.stop.load(Ordering::Relaxed) {
                    if !send_latest_snapshot(&shared, &mut ch) {
                        return;
                    }
                    let mut slept = Duration::ZERO;
                    while slept < step && !shared.stop.load(Ordering::Relaxed) {
                        thread::sleep(Duration::from_millis(100));
                        slept += Duration::from_millis(100);
                    }
                }
                break;
            }
        }
    }
}

fn send_latest_snapshot(shared: &ServerShared, ch: &mut EncryptedChannel) -> bool {
    let payload = shared.latest.read().ok().and_then(|g| {
        g.snapshot
            .as_ref()
            .map(|s| (s.clone(), g.history.clone()))
    });
    match payload {
        Some((snap, hist)) => ch
            .send_json(&PeerResponse::Snapshot {
                host: shared.ident.host_info(),
                snapshot: Box::new(snap),
                history: hist,
            })
            .is_ok(),
        None => ch
            .send_json(&PeerResponse::Error {
                message: "Host snapshot warming up — retry shortly".to_string(),
            })
            .is_ok(),
    }
}

struct ClientCountGuard<'a> {
    counter: &'a AtomicUsize,
}

impl Drop for ClientCountGuard<'_> {
    fn drop(&mut self) {
        self.counter.fetch_sub(1, Ordering::Relaxed);
    }
}

// ---------------------------------------------------------------------------
// Peer Client (Viewer side — pairing + on-demand encrypted 1 Hz subscription)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RemotePeerState {
    pub connected: bool,
    pub host: Option<PeerHostInfo>,
    pub snapshot: Option<TelemetrySnapshot>,
    pub history: PeerHistorySummary,
    pub latency_ms: u64,
    pub last_update_unix: u64,
    pub error: Option<String>,
}

fn connect_tcp(host: &str, port: u16, timeout: Duration) -> Result<TcpStream, String> {
    let addr_str = format!("{host}:{port}");
    let mut addrs: Vec<SocketAddr> = addr_str
        .to_socket_addrs()
        .map_err(|e| format!("resolve {addr_str}: {e}"))?
        .collect();
    // Prefer IPv4 over link-local IPv6 on LAN to avoid 3s mDNS IPv6 connect stalls
    addrs.sort_by_key(|a| if a.is_ipv4() { 0u8 } else { 1u8 });
    let mut last_err = "no addresses resolved".to_string();
    for addr in addrs {
        match TcpStream::connect_timeout(&addr, timeout) {
            Ok(s) => {
                let _ = s.set_nodelay(true);
                let _ = s.set_read_timeout(Some(Duration::from_secs(8)));
                let _ = s.set_write_timeout(Some(Duration::from_secs(8)));
                return Ok(s);
            }
            Err(e) => last_err = e.to_string(),
        }
    }
    Err(format!("connect {addr_str}: {last_err}"))
}

/// Pair this device with a remote OpenStatMenus host using its 6-digit PIN.
/// Saves the remote host into `<storage_dir>/paired_peers.json` and returns the `PairedPeer`.
pub fn pair_with_host(
    storage_dir: &Path,
    host: &str,
    port: u16,
    pin: &str,
) -> Result<PairedPeer, String> {
    let pin = pin.trim();
    if pin.len() != 6 || !pin.chars().all(|c| c.is_ascii_digit()) {
        return Err("Pairing PIN must be 6 digits".to_string());
    }
    let ident = PeerIdentity::load_or_create(storage_dir, None)?;
    let stream = connect_tcp(host, port, Duration::from_secs(5))?;
    let (mut ch, _server_id) = client_handshake(stream, &ident)?;

    let pin_mac_hex = compute_hmac_hex(pin.as_bytes(), &ch.transcript)?;
    ch.send_json(&AuthRequest::Pair {
        pin_mac_hex,
        client_pubkey_hex: ident.pubkey_hex.clone(),
        client_name: ident.name.clone(),
        client_os: ident.os.clone(),
        client_arch: ident.arch.clone(),
    })?;

    match ch.recv_json::<AuthResponse>()? {
        AuthResponse::Ok {
            server_pubkey_hex,
            host: info,
        } => {
            let now = unix_now();
            let paired = PairedPeer {
                id: info.id,
                name: info.name,
                os: info.os,
                arch: info.arch,
                pubkey_hex: server_pubkey_hex,
                fingerprint: info.fingerprint,
                last_host: host.to_string(),
                last_port: port,
                paired_at_unix: now,
                last_seen_unix: now,
            };
            let mut ts = PeerTrustStore::load(storage_dir);
            ts.upsert(paired.clone());
            ts.save(storage_dir)?;
            Ok(paired)
        }
        AuthResponse::Err { message } => Err(message),
    }
}

fn connect_authenticated_channel(
    storage_dir: &Path,
    peer_id: &str,
    host_override: Option<&str>,
    port_override: Option<u16>,
) -> Result<(EncryptedChannel, PeerHostInfo, u64), String> {
    let ident = PeerIdentity::load_or_create(storage_dir, None)?;
    let ts = PeerTrustStore::load(storage_dir);
    let peer = ts
        .get(peer_id)
        .ok_or_else(|| format!("peer '{peer_id}' is not paired"))?;
    let host = host_override
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(&peer.last_host);
    let port = port_override.filter(|&p| p > 0).unwrap_or(peer.last_port);

    let t0 = Instant::now();
    let stream = connect_tcp(host, port, Duration::from_secs(5))?;
    let (mut ch, _server_id) = client_handshake(stream, &ident)?;

    let server_pk = PublicKey::from(hex_decode_32(&peer.pubkey_hex)?);
    let client_sk = ident.static_secret()?;
    let static_shared = client_sk.diffie_hellman(&server_pk);
    let key_mac_hex = compute_hmac_hex(static_shared.as_bytes(), &ch.transcript)?;
    ch.send_json(&AuthRequest::Paired { key_mac_hex })?;

    match ch.recv_json::<AuthResponse>()? {
        AuthResponse::Ok {
            host: host_info, ..
        } => {
            let latency_ms = t0.elapsed().as_millis() as u64;
            Ok((ch, host_info, latency_ms))
        }
        AuthResponse::Err { message } => Err(message),
    }
}

/// One-shot authenticated read-only snapshot fetch from a paired host (used by CLI & MCP).
pub fn fetch_peer_snapshot_once(
    storage_dir: &Path,
    peer_id: &str,
    host_override: Option<&str>,
    port_override: Option<u16>,
) -> Result<RemotePeerState, String> {
    let (mut ch, host_info, latency_ms) =
        connect_authenticated_channel(storage_dir, peer_id, host_override, port_override)?;
    ch.send_json(&PeerRequest::GetSnapshot)?;
    match ch.recv_json::<PeerResponse>()? {
        PeerResponse::Snapshot {
            host,
            snapshot,
            history,
        } => Ok(RemotePeerState {
            connected: true,
            host: Some(host),
            snapshot: Some(*snapshot),
            history,
            latency_ms,
            last_update_unix: unix_now(),
            error: None,
        }),
        PeerResponse::Error { message } => Err(message),
        _ => Ok(RemotePeerState {
            connected: true,
            host: Some(host_info),
            snapshot: None,
            history: PeerHistorySummary::default(),
            latency_ms,
            last_update_unix: unix_now(),
            error: Some("unexpected response".to_string()),
        }),
    }
}

/// Persistent background subscription session to a single paired host.
/// Closes immediately on `stop()` or `Drop` (0 idle traffic).
pub struct RemotePeerSession {
    stop: Arc<AtomicBool>,
    state: Arc<Mutex<RemotePeerState>>,
    worker: Option<JoinHandle<()>>,
}

impl RemotePeerSession {
    pub fn connect(
        storage_dir: PathBuf,
        peer_id: String,
        host_override: Option<String>,
        port_override: Option<u16>,
        interval_ms: u64,
    ) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let state = Arc::new(Mutex::new(RemotePeerState::default()));

        let s_stop = Arc::clone(&stop);
        let s_state = Arc::clone(&state);
        let worker = thread::Builder::new()
            .name("ostat-peer-client".to_string())
            .spawn(move || {
                while !s_stop.load(Ordering::Relaxed) {
                    match connect_authenticated_channel(
                        &storage_dir,
                        &peer_id,
                        host_override.as_deref(),
                        port_override,
                    ) {
                        Ok((mut ch, host_info, latency_ms)) => {
                            if let Ok(mut g) = s_state.lock() {
                                g.connected = true;
                                g.host = Some(host_info);
                                g.latency_ms = latency_ms;
                                g.error = None;
                            }
                            if ch
                                .send_json(&PeerRequest::Subscribe { interval_ms })
                                .is_err()
                            {
                                continue;
                            }
                            let _ = ch.stream.set_read_timeout(Some(Duration::from_secs(5)));
                            while !s_stop.load(Ordering::Relaxed) {
                                match ch.recv_json::<PeerResponse>() {
                                    Ok(PeerResponse::Snapshot {
                                        host,
                                        snapshot,
                                        history,
                                    }) => {
                                        if let Ok(mut g) = s_state.lock() {
                                            g.connected = true;
                                            g.host = Some(host);
                                            g.snapshot = Some(*snapshot);
                                            g.history = history;
                                            g.last_update_unix = unix_now();
                                            g.error = None;
                                        }
                                    }
                                    Ok(PeerResponse::Error { message }) => {
                                        if let Ok(mut g) = s_state.lock() {
                                            g.error = Some(message);
                                        }
                                    }
                                    Ok(_) => {}
                                    Err(e) => {
                                        if let Ok(mut g) = s_state.lock() {
                                            g.connected = false;
                                            g.error = Some(e);
                                        }
                                        break;
                                    }
                                }
                            }
                        }
                        Err(e) => {
                            if let Ok(mut g) = s_state.lock() {
                                g.connected = false;
                                g.error = Some(e);
                            }
                        }
                    }
                    // Backoff before reconnect if still active
                    for _ in 0..20 {
                        if s_stop.load(Ordering::Relaxed) {
                            break;
                        }
                        thread::sleep(Duration::from_millis(100));
                    }
                }
            })
            .ok();

        Self {
            stop,
            state,
            worker,
        }
    }

    pub fn latest_state(&self) -> RemotePeerState {
        self.state
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default()
    }

    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(h) = self.worker.take() {
            let _ = h.join();
        }
    }
}

impl Drop for RemotePeerSession {
    fn drop(&mut self) {
        self.stop();
    }
}

// ---------------------------------------------------------------------------
// Quick Bonjour Discovery Helper (CLI / Desktop)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoveredPeer {
    pub name: String,
    pub host: String,
    pub port: u16,
    pub id: Option<String>,
    pub os: Option<String>,
    pub arch: Option<String>,
    pub fingerprint: Option<String>,
}

/// Quick on-demand Bonjour discovery for `_ostatmenus._tcp` peers on macOS (uses `dns-sd` with SIGTERM flush).
pub fn discover_bonjour_peers_quick(timeout_ms: u64) -> Vec<DiscoveredPeer> {
    #[cfg(target_os = "macos")]
    {
        use std::process::{Command, Stdio};
        let child = match Command::new("/usr/bin/dns-sd")
            .args(["-B", BONJOUR_SERVICE_TYPE, "local."])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
        {
            Ok(c) => c,
            Err(_) => return Vec::new(),
        };
        thread::sleep(Duration::from_millis(timeout_ms.clamp(300, 3000)));
        unsafe {
            libc::kill(child.id() as libc::pid_t, libc::SIGTERM);
        }
        let out = match child.wait_with_output() {
            Ok(o) => o,
            Err(_) => return Vec::new(),
        };
        let text = String::from_utf8_lossy(&out.stdout);
        let mut names = Vec::new();
        for line in text.lines() {
            if line.contains("Add") && line.contains(BONJOUR_SERVICE_TYPE) {
                if let Some(idx) = line.find(BONJOUR_SERVICE_TYPE) {
                    let tail = line[idx + BONJOUR_SERVICE_TYPE.len()..]
                        .trim_start_matches('.')
                        .trim();
                    if !tail.is_empty() && !names.iter().any(|n| n == tail) {
                        names.push(tail.to_string());
                    }
                }
            }
        }
        let self_id = PeerIdentity::load_or_create(&default_storage_dir(), None)
            .ok()
            .map(|i| i.id);
        let mut results = Vec::new();
        for name in names {
            if let Some(peer) = resolve_bonjour_instance_macos(&name) {
                if self_id.is_some() && peer.id == self_id {
                    continue;
                }
                results.push(peer);
            }
        }
        results
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = timeout_ms;
        Vec::new()
    }
}

#[cfg(target_os = "macos")]
fn resolve_bonjour_instance_macos(instance_name: &str) -> Option<DiscoveredPeer> {
    use std::process::{Command, Stdio};
    let child = Command::new("/usr/bin/dns-sd")
        .args(["-L", instance_name, BONJOUR_SERVICE_TYPE, "local."])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    thread::sleep(Duration::from_millis(450));
    unsafe {
        libc::kill(child.id() as libc::pid_t, libc::SIGTERM);
    }
    let out = child.wait_with_output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout);

    let mut host = String::new();
    let mut port = DEFAULT_PEER_PORT;
    let mut txt_map: HashMap<String, String> = HashMap::new();

    for line in text.lines() {
        if let Some(pos) = line.find("can be reached at ") {
            let rest = &line[pos + "can be reached at ".len()..];
            if let Some(hp) = rest.split_whitespace().next() {
                if let Some((h, p)) = hp.rsplit_once(':') {
                    host = h.trim_end_matches('.').to_string();
                    if let Ok(parsed) = p.parse::<u16>() {
                        port = parsed;
                    }
                }
            }
        } else if line.contains("id=") || line.contains("fp=") {
            // Unescape Bonjour `\ ` spaces before splitting key=value tokens
            let normalized = line.replace("\\ ", "\u{001F}");
            for tok in normalized.split_whitespace() {
                if let Some((k, v)) = tok.split_once('=') {
                    txt_map.insert(k.to_string(), v.replace('\u{001F}', " "));
                }
            }
        }
    }
    if host.is_empty() {
        return None;
    }
    Some(DiscoveredPeer {
        name: txt_map
            .get("name")
            .cloned()
            .unwrap_or_else(|| instance_name.to_string()),
        host,
        port,
        id: txt_map.get("id").cloned(),
        os: txt_map.get("os").cloned(),
        arch: txt_map.get("arch").cloned(),
        fingerprint: txt_map.get("fp").cloned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::TelemetryCollector;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ostat_peer_test_{tag}_{}", unix_now()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn x25519_chacha20_roundtrip_and_tamper_rejection() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();

        let s_dir = temp_dir("crypto_srv");
        let c_dir = temp_dir("crypto_cli");
        let s_id = PeerIdentity::load_or_create(&s_dir, Some("Server")).unwrap();
        let c_id = PeerIdentity::load_or_create(&c_dir, Some("Client")).unwrap();

        let s_id_clone = s_id.clone();
        let expected_cid = c_id.id.clone();
        let t = thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let (mut ch, cid) = server_handshake(stream, &s_id_clone).unwrap();
            assert_eq!(cid, expected_cid);
            let msg: serde_json::Value = ch.recv_json().unwrap();
            assert_eq!(msg["hello"], "openstatmenus");
            ch.send_json(&serde_json::json!({"ok": true})).unwrap();
            // Send a deliberately tampered frame
            let mut raw = vec![0u8; 32];
            raw[0] = 0xAA;
            let _ = write_raw_frame(&mut ch.stream, &raw);
        });

        let stream = TcpStream::connect(addr).unwrap();
        let (mut ch, sid) = client_handshake(stream, &c_id).unwrap();
        assert_eq!(sid, s_id.id);
        ch.send_json(&serde_json::json!({"hello": "openstatmenus"}))
            .unwrap();
        let reply: serde_json::Value = ch.recv_json().unwrap();
        assert_eq!(reply["ok"], true);
        // Tampered frame MUST fail AEAD auth
        assert!(ch.recv_bytes().is_err());

        t.join().unwrap();
        let _ = fs::remove_dir_all(&s_dir);
        let _ = fs::remove_dir_all(&c_dir);
    }

    #[test]
    fn pin_pairing_success_wrong_pin_rejected_and_reconnect_without_pin() {
        let s_dir = temp_dir("pair_srv");
        let c_dir = temp_dir("pair_cli");

        let mut server = PeerServer::start(s_dir.clone(), Some("Test Mac Studio"), 0, false)
            .expect("start server");
        let mut collector = TelemetryCollector::new(10);
        let snap = collector.sample();
        server.update_telemetry(&snap, &collector.history);

        let ticket = server.start_pairing().expect("start pairing");
        assert_eq!(ticket.pin.len(), 6);
        assert!(ticket.qr_uri.starts_with("ostatmenus://pair?"));

        // 1. Wrong PIN must be rejected
        let wrong_pin = if ticket.pin == "000000" {
            "111111"
        } else {
            "000000"
        };
        assert!(pair_with_host(&c_dir, "127.0.0.1", server.bound_port(), wrong_pin).is_err());

        // 2. Correct PIN succeeds and saves peer
        let paired = pair_with_host(&c_dir, "127.0.0.1", server.bound_port(), &ticket.pin)
            .expect("pair with valid PIN");
        assert_eq!(paired.name, "Test Mac Studio");
        assert_eq!(server.paired_peers().len(), 1);

        // 3. Reconnect WITHOUT PIN using saved static key & fetch live snapshot
        let remote = fetch_peer_snapshot_once(&c_dir, &paired.id, None, None)
            .expect("fetch snapshot without PIN");
        assert!(remote.connected);
        assert!(remote.snapshot.is_some());
        assert_eq!(remote.host.unwrap().name, "Test Mac Studio");

        // 4. Revoke client on server -> subsequent reconnect MUST fail
        let client_peer_id = server.paired_peers()[0].id.clone();
        assert!(server.revoke_peer(&client_peer_id));
        assert!(fetch_peer_snapshot_once(&c_dir, &paired.id, None, None).is_err());

        server.stop();
        let _ = fs::remove_dir_all(&s_dir);
        let _ = fs::remove_dir_all(&c_dir);
    }

    #[test]
    fn read_only_enforcement_rejects_unknown_ops() {
        let s_dir = temp_dir("ro_srv");
        let c_dir = temp_dir("ro_cli");

        let mut server =
            PeerServer::start(s_dir.clone(), Some("RO Host"), 0, false).expect("start server");
        let ticket = server.start_pairing().expect("start pairing");
        let paired = pair_with_host(&c_dir, "127.0.0.1", server.bound_port(), &ticket.pin)
            .expect("pair");

        let (mut ch, _, _) =
            connect_authenticated_channel(&c_dir, &paired.id, None, None).expect("connect");
        // Attempt an unauthorized mutating op
        ch.send_json(&serde_json::json!({"op": "kill_process", "pid": 1234}))
            .unwrap();
        let resp: PeerResponse = ch.recv_json().unwrap();
        match resp {
            PeerResponse::Error { message } => {
                assert!(message.contains("read-only"));
            }
            other => panic!("expected read-only error, got {other:?}"),
        }

        server.stop();
        let _ = fs::remove_dir_all(&s_dir);
        let _ = fs::remove_dir_all(&c_dir);
    }
}
