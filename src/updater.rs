use std::io::{Cursor, Read, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use winit::event_loop::EventLoopProxy;

use crate::app::AppEvent;
use crate::decoder::video::local_ffmpeg_dir;

static FFMPEG_DOWNLOADING: AtomicBool = AtomicBool::new(false);

fn download_stream_with_progress<R: Read, W: Write>(
    mut reader: R,
    mut writer: W,
    total_bytes: Option<u64>,
    label: &str,
    proxy: &EventLoopProxy<AppEvent>,
) -> Result<(), String> {
    let mut buf = [0u8; 65536];
    let mut downloaded: u64 = 0;
    let mut last_pct: i32 = -1;
    let mut last_report = Instant::now() - Duration::from_secs(1);

    loop {
        let n = reader.read(&mut buf).map_err(|e| format!("Read error: {e}"))?;
        if n == 0 {
            break;
        }
        writer
            .write_all(&buf[..n])
            .map_err(|e| format!("Write error: {e}"))?;
        downloaded += n as u64;

        let should_report = if let Some(total) = total_bytes.filter(|&t| t > 0) {
            let pct = ((downloaded as f64 / total as f64) * 100.0).min(100.0) as i32;
            if pct != last_pct && (pct == 100 || last_report.elapsed() >= Duration::from_millis(120))
            {
                last_pct = pct;
                true
            } else {
                false
            }
        } else {
            last_report.elapsed() >= Duration::from_millis(250)
        };

        if should_report {
            last_report = Instant::now();
            let dl_mb = downloaded as f64 / (1024.0 * 1024.0);
            let msg = if let Some(total) = total_bytes.filter(|&t| t > 0) {
                let total_mb = total as f64 / (1024.0 * 1024.0);
                let pct = ((downloaded as f64 / total as f64) * 100.0).min(100.0);
                format!("{label} {pct:.0}% ({dl_mb:.1} / {total_mb:.1} MB)")
            } else {
                format!("{label} {dl_mb:.1} MB")
            };
            let _ = proxy.send_event(AppEvent::SettingsStatus(msg));
        }
    }

    Ok(())
}

pub fn download_ffmpeg_async(proxy: EventLoopProxy<AppEvent>) {
    if FFMPEG_DOWNLOADING
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return;
    }

    std::thread::spawn(move || {
        struct Guard;
        impl Drop for Guard {
            fn drop(&mut self) {
                FFMPEG_DOWNLOADING.store(false, Ordering::SeqCst);
            }
        }
        let _guard = Guard;

        let _ = proxy.send_event(AppEvent::SettingsStatus(
            "Connecting to FFmpeg download…".to_string(),
        ));

        let url = "https://www.gyan.dev/ffmpeg/builds/ffmpeg-release-essentials.zip";
        let resp = match ureq::get(url).call() {
            Ok(r) => r,
            Err(e) => {
                let _ = proxy.send_event(AppEvent::SettingsStatus(format!(
                    "FFmpeg download failed: {e}"
                )));
                return;
            }
        };

        let total_bytes = resp
            .headers()
            .get("content-length")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.parse::<u64>().ok());

        let mut bytes = Vec::with_capacity(total_bytes.unwrap_or(0) as usize);
        if let Err(msg) = download_stream_with_progress(
            resp.into_body().into_reader(),
            &mut bytes,
            total_bytes,
            "Downloading FFmpeg…",
            &proxy,
        ) {
            let _ = proxy.send_event(AppEvent::SettingsStatus(msg));
            return;
        }

        let _ = proxy.send_event(AppEvent::SettingsStatus(
            "Extracting FFmpeg binaries…".to_string(),
        ));

        let Some(dest_dir) = local_ffmpeg_dir() else {
            let _ = proxy.send_event(AppEvent::SettingsStatus(
                "Cannot locate AppData directory".to_string(),
            ));
            return;
        };
        let _ = std::fs::create_dir_all(&dest_dir);

        let mut archive = match zip::ZipArchive::new(Cursor::new(bytes)) {
            Ok(a) => a,
            Err(e) => {
                let _ = proxy.send_event(AppEvent::SettingsStatus(format!("Zip error: {e}")));
                return;
            }
        };

        let mut extracted = 0;
        for i in 0..archive.len() {
            if let Ok(mut file) = archive.by_index(i) {
                let name = file.name().to_string();
                if name.ends_with("/bin/ffmpeg.exe") || name.ends_with("/bin/ffprobe.exe") {
                    let fname = PathBuf::from(&name)
                        .file_name()
                        .unwrap()
                        .to_string_lossy()
                        .to_string();
                    let out_path = dest_dir.join(&fname);
                    match std::fs::File::create(&out_path) {
                        Ok(mut out) => {
                            if std::io::copy(&mut file, &mut out).is_ok() {
                                extracted += 1;
                            }
                        }
                        Err(e) => {
                            let _ = proxy.send_event(AppEvent::SettingsStatus(format!(
                                "Cannot write {fname} (close any open video first): {e}"
                            )));
                            return;
                        }
                    }
                }
            }
        }

        if extracted >= 2 {
            let _ = proxy.send_event(AppEvent::SettingsStatus(
                "FFmpeg installed & updated! (100%)".to_string(),
            ));
        } else {
            let _ = proxy.send_event(AppEvent::SettingsStatus(
                "FFmpeg archive missing binaries".to_string(),
            ));
        }
    });
}

fn parse_semver(v: &str) -> (u64, u64, u64) {
    let clean = v.trim().trim_start_matches('v').split('-').next().unwrap_or("");
    let mut parts = clean.split('.');
    let major = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let minor = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let patch = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    (major, minor, patch)
}

fn is_newer_version(latest: &str, current: &str) -> bool {
    parse_semver(latest) > parse_semver(current)
}

pub fn check_github_updates_async(proxy: EventLoopProxy<AppEvent>, silent_if_latest: bool) {
    std::thread::spawn(move || {
        if !silent_if_latest {
            let _ = proxy.send_event(AppEvent::SettingsStatus(
                "Checking GitHub for updates…".to_string(),
            ));
        }

        let url = "https://api.github.com/repos/leohaghighi/Peek/releases/latest";
        let resp = match ureq::get(url)
            .header("User-Agent", "Peek-Updater")
            .call()
        {
            Ok(r) => r,
            Err(e) => {
                if !silent_if_latest {
                    let _ = proxy.send_event(AppEvent::SettingsStatus(format!(
                        "Update check failed: {e}"
                    )));
                }
                return;
            }
        };

        let Ok(json): Result<serde_json::Value, _> = resp.into_body().read_json() else {
            return;
        };

        let tag = json["tag_name"].as_str().unwrap_or("");
        let latest = tag.trim_start_matches('v');
        let current = env!("CARGO_PKG_VERSION");

        if latest.is_empty() || !is_newer_version(latest, current) {
            if !silent_if_latest {
                let _ = proxy.send_event(AppEvent::SettingsStatus(format!(
                    "You are on the latest version (v{current})"
                )));
            }
            return;
        }

        let setup_url = json["assets"]
            .as_array()
            .and_then(|arr| {
                arr.iter().find_map(|a| {
                    let name = a["name"].as_str().unwrap_or("");
                    if name.eq_ignore_ascii_case("Peek-Setup-x64.exe") {
                        a["browser_download_url"].as_str().map(str::to_string)
                    } else {
                        None
                    }
                })
            });

        let Some(dl_url) = setup_url else {
            let _ = proxy.send_event(AppEvent::SettingsStatus(format!(
                "Update v{latest} found on GitHub (no installer asset)"
            )));
            return;
        };

        let _ = proxy.send_event(AppEvent::SettingsStatus(format!(
            "Downloading Peek v{latest}… 0%"
        )));

        if let Ok(dl_resp) = ureq::get(&dl_url).call() {
            let total_bytes = dl_resp
                .headers()
                .get("content-length")
                .and_then(|v| v.to_str().ok())
                .and_then(|s| s.parse::<u64>().ok());
            let installer_path = std::env::temp_dir().join("Peek-Setup-x64.exe");
            if let Ok(out) = std::fs::File::create(&installer_path) {
                let label = format!("Downloading Peek v{latest}…");
                if download_stream_with_progress(
                    dl_resp.into_body().into_reader(),
                    out,
                    total_bytes,
                    &label,
                    &proxy,
                )
                .is_ok()
                {
                    let _ = std::process::Command::new(&installer_path).spawn();
                    let _ = proxy.send_event(AppEvent::SettingsStatus(format!(
                        "Launching installer for v{latest}…"
                    )));
                    return;
                }
            }
        }

        let _ = proxy.send_event(AppEvent::SettingsStatus(
            "Failed to download update installer".to_string(),
        ));
    });
}
