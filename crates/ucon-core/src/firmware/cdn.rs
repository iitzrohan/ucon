//! Checks GameSir's official CDN (`pc-connect-update.gamesir-cdn.com/latest.yml`)
//! for the latest GameSir Connect release and extracts Cyclone 2 `.ufw` firmware packages
//! on macOS (via `7z` if available).

use md5::{Digest, Md5};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Read;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;
use thiserror::Error;
use ureq::unversioned::{
    resolver::{DefaultResolver, ResolvedSocketAddrs, Resolver},
    transport::{DefaultConnector, NextTimeout},
};

pub const GAMESIR_CDN_BASE: &str = "https://pc-connect-update.gamesir-cdn.com";
pub const GAMESIR_LATEST_YML: &str = "https://pc-connect-update.gamesir-cdn.com/latest.yml";

/// Pinned upstream source for JieLi BR23 USB SRAM loader (`br23loader.bin`),
/// fetched on demand at runtime and verified against its exact size and MD5
/// digest so no proprietary vendor binary blobs are stored in this repository.
pub const BR23_LOADER_URL: &str = "https://raw.githubusercontent.com/kagaimiq/jl-uboot-tool/adb3f18889e88ac512ce0a3c4d8cc3d3cb30696a/data/loaderblobs/usb/br23loader.bin";
pub const BR23_LOADER_SIZE: usize = 11_264;
pub const BR23_LOADER_MD5: &str = "5370a88c0015ab676d299a2e9cf3b3f4";

#[derive(Debug, Error)]
pub enum CdnError {
    #[error("network request failed: {0}")]
    Http(String),
    #[error("failed to parse latest.yml: {0}")]
    Parse(String),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("extraction error: {0}")]
    Extract(String),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ConnectRelease {
    pub version: String,
    pub path: String,
    pub download_url: String,
    pub size: u64,
    pub release_date: String,
}

/// Custom resolver that tries OS DNS first, then falls back to IPv4 DNS-over-HTTPS
/// (`1.1.1.1` / `8.8.8.8` over direct IP literals) to bypass macOS `mDNSResponder`
/// negative-cache failures caused by `pc-connect-update.gamesir-cdn.com.eo.dnse1.com`
/// returning `REFUSED` on AAAA queries.
#[derive(Debug, Default)]
struct DohFallbackResolver;

impl Resolver for DohFallbackResolver {
    fn resolve(
        &self,
        uri: &ureq::http::Uri,
        config: &ureq::config::Config,
        timeout: NextTimeout,
    ) -> Result<ResolvedSocketAddrs, ureq::Error> {
        let default = DefaultResolver::default();
        if let Ok(addrs) = default.resolve(uri, config, timeout)
            && !addrs.is_empty()
        {
            return Ok(addrs);
        }

        let host = uri.host().ok_or(ureq::Error::HostNotFound)?;
        let port = uri
            .port_u16()
            .unwrap_or(if uri.scheme_str() == Some("http") { 80 } else { 443 });

        let mut out = self.empty();
        if let Ok(ip) = host.parse::<IpAddr>() {
            out.push(SocketAddr::new(ip, port));
            return Ok(out);
        }

        let ips = resolve_ipv4_via_doh(host).ok_or(ureq::Error::HostNotFound)?;
        for ip in ips.into_iter().take(16) {
            out.push(SocketAddr::new(IpAddr::V4(ip), port));
        }
        if out.is_empty() {
            Err(ureq::Error::HostNotFound)
        } else {
            Ok(out)
        }
    }
}

fn resolve_ipv4_via_doh(host: &str) -> Option<Vec<Ipv4Addr>> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(8)))
        .build()
        .into();

    let endpoints = [
        format!("https://1.1.1.1/dns-query?name={host}&type=A"),
        format!("https://8.8.8.8/resolve?name={host}&type=A"),
    ];

    for url in endpoints {
        let Ok(mut resp) = agent
            .get(&url)
            .header("Accept", "application/dns-json")
            .call()
        else {
            continue;
        };
        let Ok(body) = resp.body_mut().read_to_string() else {
            continue;
        };
        let Ok(json) = serde_json::from_str::<serde_json::Value>(&body) else {
            continue;
        };
        if let Some(answers) = json.get("Answer").and_then(|v| v.as_array()) {
            let ips: Vec<Ipv4Addr> = answers
                .iter()
                .filter(|a| a.get("type").and_then(|t| t.as_u64()) == Some(1))
                .filter_map(|a| a.get("data").and_then(|d| d.as_str()))
                .filter_map(|s| s.parse::<Ipv4Addr>().ok())
                .collect();
            if !ips.is_empty() {
                return Some(ips);
            }
        }
    }
    None
}

fn http_agent(global_timeout: Option<Duration>) -> ureq::Agent {
    let config = ureq::Agent::config_builder()
        .ip_family(ureq::config::IpFamily::Ipv4Only)
        .timeout_global(global_timeout)
        .build();
    ureq::Agent::with_parts(config, DefaultConnector::default(), DohFallbackResolver)
}

/// Fetches the latest official GameSir Connect release metadata from GameSir's CDN.
pub fn fetch_latest_release() -> Result<ConnectRelease, CdnError> {
    let agent = http_agent(Some(Duration::from_secs(20)));
    let body = agent
        .get(GAMESIR_LATEST_YML)
        .call()
        .map_err(|e| CdnError::Http(e.to_string()))?
        .body_mut()
        .read_to_string()
        .map_err(|e| CdnError::Http(e.to_string()))?;

    let mut version = String::new();
    let mut path = String::new();
    let mut size = 0u64;
    let mut release_date = String::new();

    for line in body.lines() {
        let t = line.trim();
        if let Some(v) = t.strip_prefix("version:") {
            version = v.trim().trim_matches('\'').trim_matches('"').to_string();
        } else if let Some(v) = t.strip_prefix("path:") {
            path = v.trim().trim_matches('\'').trim_matches('"').to_string();
        } else if let Some(v) = t.strip_prefix("size:") {
            size = v.trim().parse().unwrap_or(0);
        } else if let Some(v) = t.strip_prefix("releaseDate:") {
            release_date = v.trim().trim_matches('\'').trim_matches('"').to_string();
        }
    }

    if version.is_empty() || path.is_empty() {
        return Err(CdnError::Parse("missing version or path in latest.yml".into()));
    }

    let encoded_path = path.replace(' ', "%20");
    let download_url = format!("{GAMESIR_CDN_BASE}/{encoded_path}");
    Ok(ConnectRelease {
        version,
        path,
        download_url,
        size,
        release_date,
    })
}

/// Cross-platform application data directory for `ucon`.
pub fn app_data_dir() -> PathBuf {
    #[cfg(target_os = "macos")]
    {
        let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
        PathBuf::from(home)
            .join("Library")
            .join("Application Support")
            .join("ucon")
    }
    #[cfg(target_os = "windows")]
    {
        let base = std::env::var("APPDATA")
            .or_else(|_| std::env::var("USERPROFILE"))
            .unwrap_or_else(|_| ".".into());
        PathBuf::from(base).join("ucon")
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        if let Ok(xdg) = std::env::var("XDG_DATA_HOME")
            && !xdg.is_empty()
        {
            return PathBuf::from(xdg).join("ucon");
        }
        let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
        PathBuf::from(home).join(".local").join("share").join("ucon")
    }
}

/// Default firmware cache directory (`.../ucon/firmware`).
pub fn default_firmware_dir() -> PathBuf {
    app_data_dir().join("firmware")
}

/// Legacy firmware cache directories scanned read-only so existing cached packages remain visible.
pub fn legacy_firmware_dirs() -> Vec<PathBuf> {
    #[cfg(target_os = "macos")]
    {
        let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
        vec![
            PathBuf::from(home)
                .join("Library")
                .join("Application Support")
                .join("GameSirStudio")
                .join("firmware"),
        ]
    }
    #[cfg(not(target_os = "macos"))]
    {
        Vec::new()
    }
}

/// Default flash backup directory (`.../ucon/backups`).
pub fn default_backup_dir() -> PathBuf {
    app_data_dir().join("backups")
}

/// Default local cache path for the JieLi BR23 USB SRAM loader (`br23loader.bin`).
pub fn default_br23_loader_path() -> PathBuf {
    default_firmware_dir().join("br23loader.bin")
}

/// Verifies that a `br23loader.bin` buffer matches the exact expected size and MD5 checksum.
pub fn verify_br23_loader(bytes: &[u8]) -> Result<(), CdnError> {
    if bytes.len() != BR23_LOADER_SIZE {
        return Err(CdnError::Parse(format!(
            "unexpected br23loader.bin size: got {} bytes, expected {BR23_LOADER_SIZE}",
            bytes.len()
        )));
    }
    let mut hasher = Md5::new();
    hasher.update(bytes);
    let digest = format!("{:x}", hasher.finalize());
    if digest != BR23_LOADER_MD5 {
        return Err(CdnError::Parse(format!(
            "br23loader.bin MD5 mismatch: got {digest}, expected {BR23_LOADER_MD5}"
        )));
    }
    Ok(())
}

/// Resolves and verifies the JieLi BR23 USB SRAM loader (`br23loader.bin`).
///
/// Search order:
/// 1. Explicit `UCON_BR23_LOADER` environment variable path
/// 2. Local cache at `app_data_dir()/firmware/br23loader.bin` (and legacy cache dirs)
/// 3. On-demand HTTPS fetch from the pinned `jl-uboot-tool` commit, verified by exact MD5
pub fn ensure_br23_loader<F>(mut on_progress: F) -> Result<Vec<u8>, CdnError>
where
    F: FnMut(&str),
{
    if let Ok(explicit) = std::env::var("UCON_BR23_LOADER")
        && !explicit.trim().is_empty()
    {
        let p = PathBuf::from(explicit.trim());
        let bytes = fs::read(&p)?;
        verify_br23_loader(&bytes)?;
        return Ok(bytes);
    }

    let cache_path = default_br23_loader_path();
    let mut candidates = vec![cache_path.clone()];
    for dir in legacy_firmware_dirs() {
        candidates.push(dir.join("br23loader.bin"));
    }

    for candidate in candidates {
        if let Ok(bytes) = fs::read(&candidate)
            && verify_br23_loader(&bytes).is_ok()
        {
            return Ok(bytes);
        }
    }

    on_progress("Downloading verified br23loader.bin (11 KB) on demand...");
    let agent = http_agent(Some(Duration::from_secs(20)));
    let mut resp = agent.get(BR23_LOADER_URL).call().map_err(|e| {
        CdnError::Http(format!(
            "failed to download br23loader.bin ({e}); place a verified copy at {} or set UCON_BR23_LOADER",
            cache_path.display()
        ))
    })?;
    let mut bytes = Vec::with_capacity(BR23_LOADER_SIZE);
    resp.body_mut()
        .as_reader()
        .take((BR23_LOADER_SIZE as u64) + 1024)
        .read_to_end(&mut bytes)?;
    verify_br23_loader(&bytes)?;

    if let Some(parent) = cache_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::write(&cache_path, &bytes);
    on_progress(&format!(
        "Cached verified br23loader.bin ({BR23_LOADER_SIZE} bytes, MD5 OK)."
    ));
    Ok(bytes)
}

/// Downloads the official GameSir Connect installer and extracts Cyclone 2 `.ufw` packages
/// (`GS_C2_*`) into `dest_dir`. Requires `7z` (`brew install p7zip`).
pub fn download_and_extract_cyclone2_ufws<F>(
    release: &ConnectRelease,
    dest_dir: &Path,
    mut on_progress: F,
) -> Result<Vec<PathBuf>, CdnError>
where
    F: FnMut(&str),
{
    let seven_z = find_7z().ok_or_else(|| {
        CdnError::Extract("`7z` not found on PATH (install with `brew install p7zip`)".into())
    })?;

    fs::create_dir_all(dest_dir)?;
    let work = dest_dir.join(format!("_tmp_{}", release.version));
    let _ = fs::remove_dir_all(&work);
    fs::create_dir_all(&work)?;

    let exe_path = work.join("setup.exe");
    on_progress(&format!(
        "Downloading GameSir Connect {} ({:.1} MB)...",
        release.version,
        release.size as f64 / (1024.0 * 1024.0)
    ));

    let agent = http_agent(None);
    let mut resp = agent
        .get(&release.download_url)
        .call()
        .map_err(|e| CdnError::Http(e.to_string()))?;
    let mut reader = resp.body_mut().as_reader();
    let mut out_file = fs::File::create(&exe_path)?;
    let mut buf = [0u8; 65536];
    let mut downloaded = 0u64;
    let mut last_pct = 999u64;
    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        std::io::Write::write_all(&mut out_file, &buf[..n])?;
        downloaded += n as u64;
        if let Some(pct) = (downloaded * 100).checked_div(release.size)
            && pct != last_pct
            && pct.is_multiple_of(10)
        {
            last_pct = pct;
            on_progress(&format!("Downloading installer... {pct}%"));
        }
    }
    drop(out_file);

    on_progress("Unpacking NSIS installer...");
    let step1 = work.join("step1");
    run_7z(&seven_z, &["x", "-y", &format!("-o{}", step1.display()), &exe_path.to_string_lossy()])?;

    let app_archive = [
        step1.join("$PLUGINSDIR").join("app-32.7z"),
        step1.join("$PLUGINSDIR").join("app-64.7z"),
    ]
    .into_iter()
    .find(|p| p.exists())
    .ok_or_else(|| CdnError::Extract("could not find app-32.7z or app-64.7z inside installer".into()))?;

    on_progress("Extracting Cyclone 2 .ufw firmware images...");
    let step2 = work.join("step2");
    run_7z(
        &seven_z,
        &[
            "x",
            "-y",
            &format!("-o{}", step2.display()),
            &app_archive.to_string_lossy(),
            "resources/dfu/packages/GS_C2_*.ufw",
        ],
    )?;

    let pkg_dir = step2.join("resources").join("dfu").join("packages");
    let mut extracted = Vec::new();
    if pkg_dir.exists() {
        for entry in fs::read_dir(&pkg_dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.extension().is_some_and(|e| e == "ufw") {
                let target = dest_dir.join(entry.file_name());
                fs::copy(&path, &target)?;
                extracted.push(target);
            }
        }
    }
    let _ = fs::remove_dir_all(&work);
    extracted.sort();
    on_progress(&format!("Extracted {} Cyclone 2 firmware package(s).", extracted.len()));
    if let Err(e) = ensure_br23_loader(&mut on_progress) {
        on_progress(&format!("Note: could not pre-cache br23loader.bin yet ({e})."));
    }
    Ok(extracted)
}

fn find_7z() -> Option<PathBuf> {
    for candidate in ["/opt/homebrew/bin/7z", "/usr/local/bin/7z", "7z"] {
        if Command::new(candidate).arg("--help").output().is_ok() {
            return Some(PathBuf::from(candidate));
        }
    }
    None
}

fn run_7z(bin: &Path, args: &[&str]) -> Result<(), CdnError> {
    let out = Command::new(bin).args(args).output()?;
    if !out.status.success() {
        return Err(CdnError::Extract(
            String::from_utf8_lossy(&out.stderr).trim().to_string(),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn br23_loader_verification_rejects_bad_size_and_digest() {
        assert!(verify_br23_loader(&[0u8; 16]).is_err());
        assert!(verify_br23_loader(&vec![0u8; BR23_LOADER_SIZE]).is_err());
    }
}
