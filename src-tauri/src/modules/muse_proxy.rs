//! Muse proxy configuration, Windows DPAPI credential storage, async loopback
//! HTTP→SOCKS5 bridge, and exit IP inspection.
//! Ported from MRtianchao/MuseDock (MIT License).

use regex::Regex;
use serde::{Deserialize, Serialize};
use std::net::SocketAddr;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Semaphore;
use tokio_util::sync::CancellationToken;
use url::Url;

const MAX_AUTH_BYTES: usize = 255;
const MAX_CONCURRENT_RELAY: usize = 100;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(7);
const HEADER_TIMEOUT: Duration = Duration::from_secs(10);
const INSPECT_TIMEOUT: Duration = Duration::from_secs(15);
const MAX_HEADER_BYTES: usize = 32 * 1024;
const EXIT_CHECK_URL: &str = "https://api.country.is/";

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MuseProxyInput {
    pub mode: String,
    #[serde(default)]
    pub address: String,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub password: String,
    #[serde(default)]
    pub preserve_existing_auth: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MuseProxyView {
    pub mode: String,
    pub address: String,
    pub has_auth: bool,
    pub username: String,
    pub label: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MuseProxyInspectResult {
    pub ip: String,
    pub country_code: String,
    pub latency_ms: u64,
    pub route_label: String,
}

#[derive(Debug, Clone)]
pub struct SocksConfig {
    pub endpoint: String,
    pub host: String,
    pub port: u16,
    pub username: String,
    pub password: String,
}

pub fn is_socks_route(route: &str) -> bool {
    route
        .trim()
        .to_ascii_lowercase()
        .starts_with("socks5://")
}

pub fn route_endpoint_part(route: &str) -> &str {
    route.split('#').next().unwrap_or(route)
}

pub fn normalize_http_proxy(value: &str) -> Result<String, String> {
    let trimmed = value.trim();
    if trimmed.eq_ignore_ascii_case("system") {
        return Ok("system".to_string());
    }
    let raw = if trimmed.contains("://") {
        trimmed.to_string()
    } else {
        format!("http://{}", trimmed)
    };
    let re = Regex::new(r"(?i)^http://[a-zA-Z0-9.\-]+(?::[0-9]{1,5})?/?$")
        .map_err(|e| e.to_string())?;
    if !re.is_match(&raw) {
        return Err("请输入 HTTP 代理地址，例如 127.0.0.1:7897。请勿包含账号、密码或路径。".to_string());
    }
    let parsed = Url::parse(&raw)
        .map_err(|_| "请输入有效的 HTTP 代理地址，例如 127.0.0.1:7897。".to_string())?;
    let host = parsed
        .host_str()
        .ok_or_else(|| "请输入有效的 HTTP 代理主机。".to_string())?;
    let port = parsed
        .port()
        .ok_or_else(|| "请输入 HTTP 代理端口（1-65535）。".to_string())?;
    if port == 0 {
        return Err("HTTP 代理端口必须在 1 到 65535 之间。".to_string());
    }
    Ok(format!("http://{}:{}", host, port))
}

pub fn normalize_socks_endpoint(value: &str) -> Result<String, String> {
    let mut raw = value.trim().to_string();
    if is_socks_route(&raw) {
        raw = raw[9..].to_string();
    }
    let re = Regex::new(r"^[a-zA-Z0-9.\-]+:[0-9]{1,5}$").map_err(|e| e.to_string())?;
    if !re.is_match(&raw) {
        return Err("请填写 SOCKS5 主机和端口，例如 proxy.example.com:1080。".to_string());
    }
    let parsed = Url::parse(&format!("socks5://{}", raw))
        .map_err(|_| "请填写有效的 SOCKS5 主机和端口，例如 proxy.example.com:1080。".to_string())?;
    let host = parsed
        .host_str()
        .ok_or_else(|| "请填写有效的 SOCKS5 主机。".to_string())?;
    let port = parsed
        .port()
        .ok_or_else(|| "请填写 SOCKS5 端口（1-65535）。".to_string())?;
    if port == 0 {
        return Err("SOCKS5 端口必须在 1 到 65535 之间。".to_string());
    }
    Ok(format!("socks5://{}:{}", host, port))
}

#[cfg(target_os = "windows")]
fn dpapi_protect(data: &[u8], entropy: &[u8]) -> Result<Vec<u8>, String> {
    use windows::Win32::Foundation::{LocalFree, HLOCAL};
    use windows::Win32::Security::Cryptography::{
        CryptProtectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };

    let input_blob = CRYPT_INTEGER_BLOB {
        cbData: u32::try_from(data.len()).map_err(|_| "凭据数据过长".to_string())?,
        pbData: data.as_ptr() as *mut u8,
    };
    let entropy_blob = CRYPT_INTEGER_BLOB {
        cbData: u32::try_from(entropy.len()).map_err(|_| "熵数据过长".to_string())?,
        pbData: entropy.as_ptr() as *mut u8,
    };
    let mut output_blob = CRYPT_INTEGER_BLOB::default();
    unsafe {
        CryptProtectData(
            &input_blob,
            windows::core::PCWSTR::null(),
            Some(&entropy_blob),
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output_blob,
        )
        .map_err(|e| format!("加密代理凭据失败: {}", e))?;
        let slice = std::slice::from_raw_parts(output_blob.pbData, output_blob.cbData as usize);
        let encrypted = slice.to_vec();
        let _ = LocalFree(HLOCAL(output_blob.pbData as *mut core::ffi::c_void));
        Ok(encrypted)
    }
}

#[cfg(target_os = "windows")]
fn dpapi_unprotect(data: &[u8], entropy: &[u8]) -> Result<Vec<u8>, String> {
    use windows::Win32::Foundation::{LocalFree, HLOCAL};
    use windows::Win32::Security::Cryptography::{
        CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };

    let input_blob = CRYPT_INTEGER_BLOB {
        cbData: u32::try_from(data.len()).map_err(|_| "凭据密文过长".to_string())?,
        pbData: data.as_ptr() as *mut u8,
    };
    let entropy_blob = CRYPT_INTEGER_BLOB {
        cbData: u32::try_from(entropy.len()).map_err(|_| "熵数据过长".to_string())?,
        pbData: entropy.as_ptr() as *mut u8,
    };
    let mut output_blob = CRYPT_INTEGER_BLOB::default();
    unsafe {
        CryptUnprotectData(
            &input_blob,
            None,
            Some(&entropy_blob),
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output_blob,
        )
        .map_err(|_| "无法解密此代理的凭据，请在当前 Windows 用户下重新填写。".to_string())?;
        let slice = std::slice::from_raw_parts(output_blob.pbData, output_blob.cbData as usize);
        let decrypted = slice.to_vec();
        let _ = LocalFree(HLOCAL(output_blob.pbData as *mut core::ffi::c_void));
        Ok(decrypted)
    }
}

#[cfg(not(target_os = "windows"))]
fn dpapi_protect(_data: &[u8], _entropy: &[u8]) -> Result<Vec<u8>, String> {
    Err("SOCKS5 凭据加密仅支持 Windows DPAPI。".to_string())
}

#[cfg(not(target_os = "windows"))]
fn dpapi_unprotect(_data: &[u8], _entropy: &[u8]) -> Result<Vec<u8>, String> {
    Err("SOCKS5 凭据解密仅支持 Windows DPAPI。".to_string())
}

pub fn pack_socks_route(raw_endpoint: &str, username: &str, password: &str) -> Result<String, String> {
    let endpoint = normalize_socks_endpoint(raw_endpoint)?;
    if username.is_empty() && password.is_empty() {
        return Ok(endpoint);
    }
    if username.is_empty()
        || password.is_empty()
        || username.len() > MAX_AUTH_BYTES
        || password.len() > MAX_AUTH_BYTES
    {
        return Err("用户名和密码请同时填写或同时留空，每项最多 255 个 UTF-8 字节。".to_string());
    }
    let payload = serde_json::to_vec(&[username, password])
        .map_err(|e| format!("序列化代理凭据失败: {}", e))?;
    let encrypted = dpapi_protect(&payload, endpoint.as_bytes())?;
    use base64::Engine;
    Ok(format!(
        "{}#{}",
        endpoint,
        base64::engine::general_purpose::STANDARD.encode(encrypted)
    ))
}

pub fn unpack_socks_route(route: &str) -> Result<SocksConfig, String> {
    let endpoint = normalize_socks_endpoint(route_endpoint_part(route))?;
    let parsed = Url::parse(&endpoint).map_err(|_| "SOCKS5 地址无效。".to_string())?;
    let host = parsed
        .host_str()
        .ok_or_else(|| "SOCKS5 主机无效。".to_string())?
        .to_string();
    let port = parsed
        .port()
        .ok_or_else(|| "SOCKS5 端口无效。".to_string())?;

    let mut username = String::new();
    let mut password = String::new();
    if let Some((_, encoded)) = route.split_once('#') {
        use base64::Engine;
        let cipher = base64::engine::general_purpose::STANDARD
            .decode(encoded.trim())
            .map_err(|_| "无法解析代理凭据密文，请重新填写。".to_string())?;
        let plain = dpapi_unprotect(&cipher, endpoint.as_bytes())?;
        let pair: Vec<String> = serde_json::from_slice(&plain)
            .map_err(|_| "无法解密此代理的凭据，请在当前 Windows 用户下重新填写。".to_string())?;
        if pair.len() != 2 {
            return Err("代理凭据格式无效，请重新填写。".to_string());
        }
        username = pair[0].clone();
        password = pair[1].clone();
    }

    Ok(SocksConfig {
        endpoint,
        host,
        port,
        username,
        password,
    })
}

pub fn build_stored_route(
    input: &MuseProxyInput,
    existing_route: Option<&str>,
    allow_default: bool,
) -> Result<String, String> {
    match input.mode.trim().to_ascii_lowercase().as_str() {
        "default" | "" => {
            if allow_default {
                Ok(String::new())
            } else {
                Ok("system".to_string())
            }
        }
        "system" => Ok("system".to_string()),
        "http" => normalize_http_proxy(&input.address),
        "socks5" => {
            let endpoint = normalize_socks_endpoint(&input.address)?;
            if input.preserve_existing_auth && input.password.is_empty() {
                if let Some(existing) = existing_route {
                    if is_socks_route(existing)
                        && route_endpoint_part(existing).eq_ignore_ascii_case(&endpoint)
                    {
                        if let Ok(old_cfg) = unpack_socks_route(existing) {
                            if old_cfg.username == input.username {
                                return Ok(existing.to_string());
                            }
                        } else if existing.contains('#') && input.username.is_empty() {
                            return Err("原凭据无法解密，请重新输入或改用其他代理。".to_string());
                        }
                    }
                }
            }
            pack_socks_route(&endpoint, &input.username, &input.password)
        }
        other => Err(format!("不支持的代理模式: {}", other)),
    }
}

pub fn format_route_label(route: &str) -> String {
    let trimmed = route.trim();
    if trimmed.is_empty() {
        return "跟随默认".to_string();
    }
    if trimmed.eq_ignore_ascii_case("system") {
        return "跟随系统".to_string();
    }
    if is_socks_route(trimmed) {
        let ep = route_endpoint_part(trimmed);
        return format!("S5 · {}", ep.strip_prefix("socks5://").unwrap_or(ep));
    }
    trimmed
        .strip_prefix("http://")
        .unwrap_or(trimmed)
        .to_string()
}

pub fn to_proxy_view(route: &str) -> MuseProxyView {
    let trimmed = route.trim();
    if trimmed.is_empty() {
        return MuseProxyView {
            mode: "default".to_string(),
            address: String::new(),
            has_auth: false,
            username: String::new(),
            label: format_route_label(trimmed),
        };
    }
    if trimmed.eq_ignore_ascii_case("system") {
        return MuseProxyView {
            mode: "system".to_string(),
            address: String::new(),
            has_auth: false,
            username: String::new(),
            label: format_route_label(trimmed),
        };
    }
    if is_socks_route(trimmed) {
        let ep = route_endpoint_part(trimmed);
        let address = ep.strip_prefix("socks5://").unwrap_or(ep).to_string();
        let has_auth = trimmed.contains('#');
        let username = if has_auth {
            unpack_socks_route(trimmed)
                .map(|cfg| cfg.username)
                .unwrap_or_default()
        } else {
            String::new()
        };
        return MuseProxyView {
            mode: "socks5".to_string(),
            address,
            has_auth,
            username,
            label: format_route_label(trimmed),
        };
    }
    MuseProxyView {
        mode: "http".to_string(),
        address: trimmed.to_string(),
        has_auth: false,
        username: String::new(),
        label: format_route_label(trimmed),
    }
}

pub async fn connect_socks5(
    cfg: &SocksConfig,
    target: Option<(&str, u16)>,
) -> Result<TcpStream, String> {
    let addr = format!("{}:{}", cfg.host, cfg.port);
    let mut stream = tokio::time::timeout(CONNECT_TIMEOUT, TcpStream::connect(&addr))
        .await
        .map_err(|_| "SOCKS5 连接超时。".to_string())?
        .map_err(|_| "无法连接 SOCKS5 主机，请检查地址和端口。".to_string())?;
    let _ = stream.set_nodelay(true);

    tokio::time::timeout(HANDSHAKE_TIMEOUT, async {
        let method: u8 = if cfg.username.is_empty() { 0x00 } else { 0x02 };
        stream
            .write_all(&[0x05, 0x01, method])
            .await
            .map_err(|_| "SOCKS5 握手发送失败。".to_string())?;
        let mut hello = [0u8; 2];
        stream
            .read_exact(&mut hello)
            .await
            .map_err(|_| "代理提前断开连接。".to_string())?;
        if hello[0] != 0x05 || hello[1] != method {
            return Err("SOCKS5 协商失败，请检查端口和认证方式。".to_string());
        }

        if method == 0x02 {
            let user_bytes = cfg.username.as_bytes();
            let pass_bytes = cfg.password.as_bytes();
            let mut auth_buf = Vec::with_capacity(3 + user_bytes.len() + pass_bytes.len());
            auth_buf.push(0x01);
            auth_buf.push(user_bytes.len() as u8);
            auth_buf.extend_from_slice(user_bytes);
            auth_buf.push(pass_bytes.len() as u8);
            auth_buf.extend_from_slice(pass_bytes);
            stream
                .write_all(&auth_buf)
                .await
                .map_err(|_| "SOCKS5 认证发送失败。".to_string())?;
            let mut auth_reply = [0u8; 2];
            stream
                .read_exact(&mut auth_reply)
                .await
                .map_err(|_| "SOCKS5 认证响应断开。".to_string())?;
            if auth_reply[0] != 0x01 || auth_reply[1] != 0x00 {
                return Err("SOCKS5 认证失败，请检查用户名和密码。".to_string());
            }
        }

        if let Some((host, port)) = target {
            let mut req = Vec::with_capacity(7 + host.len());
            req.extend_from_slice(&[0x05, 0x01, 0x00]);
            if let Ok(ip) = host.parse::<std::net::IpAddr>() {
                match ip {
                    std::net::IpAddr::V4(v4) => {
                        req.push(0x01);
                        req.extend_from_slice(&v4.octets());
                    }
                    std::net::IpAddr::V6(v6) => {
                        req.push(0x04);
                        req.extend_from_slice(&v6.octets());
                    }
                }
            } else {
                let ascii = host.trim_matches(['[', ']']).as_bytes();
                if ascii.is_empty() || ascii.len() > 255 {
                    return Err("目标域名无效。".to_string());
                }
                req.push(0x03);
                req.push(ascii.len() as u8);
                req.extend_from_slice(ascii);
            }
            req.extend_from_slice(&port.to_be_bytes());
            stream
                .write_all(&req)
                .await
                .map_err(|_| "SOCKS5 连接请求发送失败。".to_string())?;

            let mut reply = [0u8; 4];
            stream
                .read_exact(&mut reply)
                .await
                .map_err(|_| "SOCKS5 目标响应断开。".to_string())?;
            if reply[0] != 0x05 || reply[1] != 0x00 || reply[2] != 0x00 {
                return Err(format!("SOCKS5 无法连接目标，响应码 {}。", reply[1]));
            }
            let addr_len = match reply[3] {
                0x01 => 4usize,
                0x04 => 16usize,
                0x03 => {
                    let mut len_buf = [0u8; 1];
                    stream
                        .read_exact(&mut len_buf)
                        .await
                        .map_err(|_| "SOCKS5 返回地址读取失败。".to_string())?;
                    len_buf[0] as usize
                }
                _ => return Err("SOCKS5 返回地址无效。".to_string()),
            };
            let mut drain = vec![0u8; addr_len + 2];
            stream
                .read_exact(&mut drain)
                .await
                .map_err(|_| "SOCKS5 返回地址读取失败。".to_string())?;
        }
        Ok(stream)
    })
    .await
    .map_err(|_| "SOCKS5 握手超时。".to_string())?
}

pub struct MuseSocksBridge {
    pub url: String,
    cancel: CancellationToken,
    last_failure: Arc<Mutex<Option<String>>>,
}

impl MuseSocksBridge {
    pub async fn start(cfg: SocksConfig) -> Result<Self, String> {
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .map_err(|e| format!("无法启动本地 SOCKS5 转发端口: {}", e))?;
        let local_addr: SocketAddr = listener
            .local_addr()
            .map_err(|e| format!("无法获取本地转发端口: {}", e))?;
        let url = format!("http://127.0.0.1:{}", local_addr.port());
        let cancel = CancellationToken::new();
        let last_failure = Arc::new(Mutex::new(None));
        let semaphore = Arc::new(Semaphore::new(MAX_CONCURRENT_RELAY));
        let cfg = Arc::new(cfg);

        let loop_cancel = cancel.clone();
        let loop_failure = last_failure.clone();
        tokio::spawn(async move {
            loop {
                tokio::select! {
                    _ = loop_cancel.cancelled() => break,
                    accepted = listener.accept() => {
                        let Ok((client, _)) = accepted else {
                            break;
                        };
                        let Ok(permit) = semaphore.clone().try_acquire_owned() else {
                            drop(client);
                            continue;
                        };
                        let upstream_cfg = cfg.clone();
                        let fail_slot = loop_failure.clone();
                        tokio::spawn(async move {
                            let _permit = permit;
                            let _ = client.set_nodelay(true);
                            if let Err(err) = forward_http_to_socks(client, &upstream_cfg).await {
                                if let Ok(mut slot) = fail_slot.lock() {
                                    *slot = Some(err);
                                }
                            }
                        });
                    }
                }
            }
        });

        Ok(Self {
            url,
            cancel,
            last_failure,
        })
    }

    pub fn last_failure(&self) -> Option<String> {
        self.last_failure.lock().ok().and_then(|v| v.clone())
    }

    pub fn stop(&self) {
        self.cancel.cancel();
    }
}

impl Drop for MuseSocksBridge {
    fn drop(&mut self) {
        self.cancel.cancel();
    }
}

fn find_header_end(buf: &[u8]) -> Option<usize> {
    buf.windows(4).position(|w| w == b"\r\n\r\n").map(|i| i + 4)
}

async fn forward_http_to_socks(mut local: TcpStream, cfg: &SocksConfig) -> Result<(), String> {
    let mut buf = Vec::with_capacity(4096);
    let mut chunk = [0u8; 4096];
    let header_end = tokio::time::timeout(HEADER_TIMEOUT, async {
        loop {
            let n = local
                .read(&mut chunk)
                .await
                .map_err(|_| "读取本地代理请求失败".to_string())?;
            if n == 0 {
                return Ok::<Option<usize>, String>(None);
            }
            buf.extend_from_slice(&chunk[..n]);
            if let Some(end) = find_header_end(&buf) {
                return Ok(Some(end));
            }
            if buf.len() >= MAX_HEADER_BYTES {
                return Ok(None);
            }
        }
    })
    .await
    .map_err(|_| "读取本地代理请求超时".to_string())??;

    let Some(stop) = header_end else {
        return Ok(());
    };
    let head = String::from_utf8_lossy(&buf[..stop - 4]);
    let mut lines = head.split("\r\n");
    let Some(request_line) = lines.next() else {
        return Ok(());
    };
    let parts: Vec<&str> = request_line.split(' ').collect();
    if parts.len() != 3 || !parts[2].starts_with("HTTP/1.") {
        return Ok(());
    }
    let method = parts[0];
    let target = parts[1];
    let version = parts[2];
    let is_tunnel = method.eq_ignore_ascii_case("CONNECT");

    let dest_url = if is_tunnel {
        Url::parse(&format!("https://{}", target))
    } else {
        Url::parse(target)
    }
    .map_err(|_| "无效的代理目标地址".to_string())?;

    if !dest_url.username().is_empty() || dest_url.password().is_some() {
        return Ok(());
    }
    if !is_tunnel && dest_url.scheme() != "http" {
        return Ok(());
    }
    let host = dest_url
        .host_str()
        .ok_or_else(|| "缺少目标主机".to_string())?
        .to_string();
    let port = dest_url.port_or_known_default().unwrap_or(if is_tunnel { 443 } else { 80 });
    if port == 0 {
        return Ok(());
    }

    let mut remote = match connect_socks5(cfg, Some((&host, port))).await {
        Ok(stream) => stream,
        Err(err) => {
            let _ = local
                .write_all(b"HTTP/1.1 502 Bad Gateway\r\nConnection: close\r\nContent-Length: 0\r\n\r\n")
                .await;
            return Err(err);
        }
    };

    if is_tunnel {
        local
            .write_all(b"HTTP/1.1 200 Connection Established\r\n\r\n")
            .await
            .map_err(|_| "发送隧道响应失败".to_string())?;
    } else {
        let mut rebuilt = String::new();
        let path_q = match dest_url.query() {
            Some(q) => format!("{}?{}", dest_url.path(), q),
            None => dest_url.path().to_string(),
        };
        rebuilt.push_str(&format!("{} {} {}\r\n", method, path_q, version));
        for line in lines {
            let lower = line.to_ascii_lowercase();
            if lower.starts_with("proxy-")
                || lower.starts_with("connection:")
                || lower.starts_with("keep-alive:")
            {
                continue;
            }
            if !line.is_empty() {
                rebuilt.push_str(line);
                rebuilt.push_str("\r\n");
            }
        }
        rebuilt.push_str("Connection: close\r\n\r\n");
        remote
            .write_all(rebuilt.as_bytes())
            .await
            .map_err(|_| "转发请求头失败".to_string())?;
    }

    if buf.len() > stop {
        remote
            .write_all(&buf[stop..])
            .await
            .map_err(|_| "转发请求体失败".to_string())?;
    }
    let _ = tokio::io::copy_bidirectional(&mut local, &mut remote).await;
    Ok(())
}

struct ActiveBridgeState {
    bridge: Option<MuseSocksBridge>,
    watcher_cancel: Option<CancellationToken>,
}

fn runtime_state() -> &'static Mutex<ActiveBridgeState> {
    static STATE: OnceLock<Mutex<ActiveBridgeState>> = OnceLock::new();
    STATE.get_or_init(|| {
        Mutex::new(ActiveBridgeState {
            bridge: None,
            watcher_cancel: None,
        })
    })
}

pub fn is_bridge_active() -> bool {
    runtime_state()
        .lock()
        .ok()
        .is_some_and(|state| state.bridge.is_some())
}

pub fn stop_bridge() {
    if let Ok(mut state) = runtime_state().lock() {
        if let Some(cancel) = state.watcher_cancel.take() {
            cancel.cancel();
        }
        if let Some(bridge) = state.bridge.take() {
            bridge.stop();
        }
    }
}

/// Starts a loopback HTTP→SOCKS5 bridge for SOCKS5 routes, or returns the
/// normalized HTTP/empty route directly for HTTP/system routes.
pub async fn start_bridge_for_route(route: &str) -> Result<String, String> {
    stop_bridge();
    let trimmed = route.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("system") {
        return Ok(String::new());
    }
    if !is_socks_route(trimmed) {
        return normalize_http_proxy(trimmed);
    }
    let cfg = unpack_socks_route(trimmed)?;
    let bridge = MuseSocksBridge::start(cfg).await?;
    let url = bridge.url.clone();
    if let Ok(mut state) = runtime_state().lock() {
        state.bridge = Some(bridge);
    }
    Ok(url)
}

/// Automatically releases the local loopback bridge once the Muse process exits.
pub fn attach_bridge_watcher(pid: u32) {
    let cancel = CancellationToken::new();
    {
        let Ok(mut state) = runtime_state().lock() else {
            return;
        };
        if state.bridge.is_none() {
            return;
        }
        if let Some(prev) = state.watcher_cancel.take() {
            prev.cancel();
        }
        state.watcher_cancel = Some(cancel.clone());
    }

    tokio::spawn(async move {
        loop {
            tokio::select! {
                _ = cancel.cancelled() => return,
                _ = tokio::time::sleep(Duration::from_secs(2)) => {
                    if !crate::modules::muse_host::is_pid_alive(pid) {
                        stop_bridge();
                        return;
                    }
                }
            }
        }
    });
}

pub async fn probe_tcp_port(http_proxy: &str) -> Result<u64, String> {
    let normalized = normalize_http_proxy(http_proxy)?;
    if normalized == "system" {
        return Ok(0);
    }
    let parsed = Url::parse(&normalized).map_err(|_| "代理地址无效。".to_string())?;
    let host = parsed
        .host_str()
        .ok_or_else(|| "代理主机无效。".to_string())?;
    let port = parsed
        .port()
        .ok_or_else(|| "代理端口无效。".to_string())?;
    let started = Instant::now();
    tokio::time::timeout(Duration::from_millis(2500), TcpStream::connect((host, port)))
        .await
        .map_err(|_| format!("代理端口无法连接，请检查 {}:{} 是否可用。", host, port))?
        .map_err(|_| format!("代理端口无法连接，请检查 {}:{} 是否可用。", host, port))?;
    Ok(started.elapsed().as_millis() as u64)
}

pub async fn preflight_route(route: &str) -> Result<(), String> {
    let trimmed = route.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("system") {
        return Ok(());
    }
    if is_socks_route(trimmed) {
        let cfg = unpack_socks_route(trimmed)?;
        let _ = connect_socks5(&cfg, None).await?;
        Ok(())
    } else {
        let _ = probe_tcp_port(trimmed).await?;
        Ok(())
    }
}

pub async fn inspect_muse_proxy(route: &str) -> Result<MuseProxyInspectResult, String> {
    let trimmed = route.trim();
    let effective = if trimmed.is_empty() { "system" } else { trimmed };
    let route_label = format_route_label(effective);

    let temp_bridge = if is_socks_route(effective) {
        let cfg = unpack_socks_route(effective)?;
        Some(MuseSocksBridge::start(cfg).await?)
    } else {
        None
    };

    let mut builder = reqwest::Client::builder()
        .timeout(INSPECT_TIMEOUT)
        .redirect(reqwest::redirect::Policy::none())
        .user_agent(concat!("RYB-Switch-Muse/", env!("CARGO_PKG_VERSION")));

    if let Some(ref bridge) = temp_bridge {
        builder = builder
            .no_proxy()
            .proxy(reqwest::Proxy::all(&bridge.url).map_err(|e| format!("代理配置无效: {}", e))?);
    } else if !effective.eq_ignore_ascii_case("system") {
        let normalized = normalize_http_proxy(effective)?;
        builder = builder
            .no_proxy()
            .proxy(reqwest::Proxy::all(&normalized).map_err(|e| format!("代理配置无效: {}", e))?);
    }

    let client = builder
        .build()
        .map_err(|e| format!("创建检测客户端失败: {}", e))?;

    let started = Instant::now();
    let resp = client.get(EXIT_CHECK_URL).send().await;
    let resp = match resp {
        Ok(r) => r,
        Err(_) => {
            if let Some(ref b) = temp_bridge {
                if let Some(reason) = b.last_failure() {
                    return Err(reason);
                }
            }
            return Err("出口检测失败，请检查代理配置和 api.country.is 的可达性。".to_string());
        }
    };
    let status = resp.status();
    if !status.is_success() {
        return Err(format!("出口检测返回异常状态码: {}", status));
    }
    let text = resp
        .text()
        .await
        .map_err(|_| "读取出口检测响应失败。".to_string())?;
    let latency_ms = started.elapsed().as_millis() as u64;

    if let Some(b) = temp_bridge {
        b.stop();
    }

    let json: serde_json::Value = serde_json::from_str(&text)
        .map_err(|_| "出口检测返回内容格式无效。".to_string())?;
    let ip_str = json
        .get("ip")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    ip_str
        .parse::<std::net::IpAddr>()
        .map_err(|_| "出口检测未返回有效 IP。".to_string())?;
    let country_code = json
        .get("country")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_ascii_uppercase();

    Ok(MuseProxyInspectResult {
        ip: ip_str,
        country_code,
        latency_ms,
        route_label,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn http_normalization_accepts_valid_and_rejects_invalid() {
        assert_eq!(
            normalize_http_proxy("127.0.0.1:7897").unwrap(),
            "http://127.0.0.1:7897"
        );
        assert_eq!(normalize_http_proxy("system").unwrap(), "system");
        for bad in [
            "http://a:b@localhost:8080",
            "https://bad.example.com:443",
            "evil'cmd",
            "http://bad:0",
            "127.0.0.1:99999",
            "127.0.0.1:7890/path",
        ] {
            assert!(normalize_http_proxy(bad).is_err(), "expected err for {bad}");
        }
    }

    #[test]
    fn socks_endpoint_normalization() {
        assert_eq!(
            normalize_socks_endpoint("proxy.example.com:1080").unwrap(),
            "socks5://proxy.example.com:1080"
        );
        assert_eq!(
            normalize_socks_endpoint("socks5://127.0.0.1:10808").unwrap(),
            "socks5://127.0.0.1:10808"
        );
        assert!(normalize_socks_endpoint("socks5://user:pass@127.0.0.1:1080").is_err());
        assert!(normalize_socks_endpoint("127.0.0.1:0").is_err());
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn dpapi_round_trip_for_socks_credentials() {
        let packed = pack_socks_route("proxy.example.com:1080", "alice", "s3cr3t!").unwrap();
        assert!(packed.starts_with("socks5://proxy.example.com:1080#"));
        assert!(!packed.contains("s3cr3t!"));
        let unpacked = unpack_socks_route(&packed).unwrap();
        assert_eq!(unpacked.host, "proxy.example.com");
        assert_eq!(unpacked.port, 1080);
        assert_eq!(unpacked.username, "alice");
        assert_eq!(unpacked.password, "s3cr3t!");
    }
}
