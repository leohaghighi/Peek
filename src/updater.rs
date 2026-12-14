use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use winit::event_loop::EventLoopProxy;

use crate::app::AppEvent;
use crate::decoder::video::{configure_hidden, local_ffmpeg_dir};
use crate::platform::strip_unc_prefix;

static FFMPEG_DOWNLOADING: AtomicBool = AtomicBool::new(false);
static UPDATE_CHECKING: AtomicBool = AtomicBool::new(false);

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

    writer.flush().map_err(|e| format!("Flush error: {e}"))?;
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

fn is_dir_writable(dir: &Path) -> bool {
    let probe = dir.join(format!(".peek_write_test_{}", std::process::id()));
    if std::fs::File::create(&probe).is_ok() {
        let _ = std::fs::remove_file(&probe);
        true
    } else {
        false
    }
}

fn validate_pe_binary(path: &Path) -> bool {
    let Ok(meta) = std::fs::metadata(path) else {
        return false;
    };
    if meta.len() < 100_000 {
        return false;
    }
    let Ok(mut f) = std::fs::File::open(path) else {
        return false;
    };
    let mut magic = [0u8; 2];
    f.read_exact(&mut magic).is_ok() && &magic == b"MZ"
}

fn launch_exe_replacement(new_exe: &Path, proxy: &EventLoopProxy<AppEvent>) {
    let Ok(raw_exe) = std::env::current_exe() else {
        let _ = proxy.send_event(AppEvent::SettingsStatus(
            "Cannot locate current peek.exe path".to_string(),
        ));
        return;
    };
    let current_exe = strip_unc_prefix(&raw_exe);
    let Some(exe_dir) = current_exe.parent() else {
        return;
    };

    let src = strip_unc_prefix(new_exe);
    let script_path = std::env::temp_dir().join("peek_apply_update.cmd");
    let script = format!(
        "@echo off\r\n\
         setlocal\r\n\
         set \"SRC={}\"\r\n\
         set \"DST={}\"\r\n\
         set /a tries=0\r\n\
         :waitloop\r\n\
         ping -n 2 127.0.0.1 >nul\r\n\
         move /Y \"%SRC%\" \"%DST%\" >nul 2>&1\r\n\
         if not errorlevel 1 goto launch\r\n\
         set /a tries+=1\r\n\
         if %tries% lss 25 goto waitloop\r\n\
         exit /b 1\r\n\
         :launch\r\n\
         start \"\" explorer.exe \"%DST%\"\r\n\
         del \"%~f0\"\r\n",
        src.display(),
        current_exe.display()
    );

    if let Err(e) = std::fs::write(&script_path, script) {
        let _ = proxy.send_event(AppEvent::SettingsStatus(format!(
            "Failed to prepare update script: {e}"
        )));
        return;
    }

    if is_dir_writable(exe_dir) {
        let mut cmd = Command::new("cmd.exe");
        configure_hidden(&mut cmd);
        cmd.arg("/C")
            .arg(&script_path)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        match cmd.spawn() {
            Ok(_) => {
                let _ = proxy.send_event(AppEvent::ApplyUpdateAndRestart);
            }
            Err(e) => {
                let _ = proxy.send_event(AppEvent::SettingsStatus(format!(
                    "Failed to launch updater: {e}"
                )));
            }
        }
    } else {
        let _ = proxy.send_event(AppEvent::SettingsStatus(
            "Requesting administrator permission to update…".to_string(),
        ));
        let escaped_script = script_path.to_string_lossy().replace('\'', "''");
        let ps_cmd = format!(
            "Start-Process -FilePath 'cmd.exe' -ArgumentList '/c \"\"{escaped_script}\"\"' -Verb RunAs -WindowStyle Hidden"
        );
        let mut cmd = Command::new("powershell.exe");
        configure_hidden(&mut cmd);
        cmd.args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &ps_cmd])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        match cmd.status() {
            Ok(st) if st.success() => {
                let _ = proxy.send_event(AppEvent::ApplyUpdateAndRestart);
            }
            _ => {
                let _ = proxy.send_event(AppEvent::SettingsStatus(
                    "Update cancelled (admin permission required).".to_string(),
                ));
            }
        }
    }
}

pub fn check_github_updates_async(proxy: EventLoopProxy<AppEvent>, silent_if_latest: bool) {
    if UPDATE_CHECKING
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return;
    }

    std::thread::spawn(move || {
        struct Guard;
        impl Drop for Guard {
            fn drop(&mut self) {
                UPDATE_CHECKING.store(false, Ordering::SeqCst);
            }
        }
        let _guard = Guard;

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
            if !silent_if_latest {
                let _ = proxy.send_event(AppEvent::SettingsStatus(
                    "Invalid response from GitHub".to_string(),
                ));
            }
            return;
        };

        let tag = json["tag_name"].as_str().unwrap_or("");
        let latest = tag.trim_start_matches('v');
        let current = env!("PEEK_VERSION");

        if latest.is_empty() || !is_newer_version(latest, current) {
            if !silent_if_latest {
                let _ = proxy.send_event(AppEvent::SettingsStatus(format!(
                    "You are on the latest version (v{current})"
                )));
            }
            return;
        }

        if silent_if_latest {
            let _ = proxy.send_event(AppEvent::Toast(format!(
                "Peek v{latest} is available (Settings → Check GitHub Updates)"
            )));
            let _ = proxy.send_event(AppEvent::SettingsStatus(format!(
                "Update v{latest} available — click Check GitHub Updates to install"
            )));
            return;
        }

        let exe_url = json["assets"].as_array().and_then(|arr| {
            arr.iter().find_map(|a| {
                let name = a["name"].as_str().unwrap_or("");
                if name.eq_ignore_ascii_case("peek.exe") {
                    a["browser_download_url"].as_str().map(str::to_string)
                } else {
                    None
                }
            })
        });

        let Some(dl_url) = exe_url else {
            let _ = proxy.send_event(AppEvent::SettingsStatus(format!(
                "Update v{latest} found on GitHub (no peek.exe asset)"
            )));
            return;
        };

        let _ = proxy.send_event(AppEvent::SettingsStatus(format!(
            "Downloading Peek v{latest}… 0%"
        )));

        let dl_resp = match ureq::get(&dl_url).header("User-Agent", "Peek-Updater").call() {
            Ok(r) => r,
            Err(e) => {
                let _ = proxy.send_event(AppEvent::SettingsStatus(format!(
                    "Failed to download update: {e}"
                )));
                return;
            }
        };

        let total_bytes = dl_resp
            .headers()
            .get("content-length")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.parse::<u64>().ok());

        let temp_exe = std::env::temp_dir().join("peek_update.exe");
        let out = match std::fs::File::create(&temp_exe) {
            Ok(f) => f,
            Err(e) => {
                let _ = proxy.send_event(AppEvent::SettingsStatus(format!(
                    "Cannot create temp update file: {e}"
                )));
                return;
            }
        };

        let label = format!("Downloading Peek v{latest}…");
        if let Err(msg) = download_stream_with_progress(
            dl_resp.into_body().into_reader(),
            out,
            total_bytes,
            &label,
            &proxy,
        ) {
            let _ = std::fs::remove_file(&temp_exe);
            let _ = proxy.send_event(AppEvent::SettingsStatus(msg));
            return;
        }

        if !validate_pe_binary(&temp_exe) {
            let _ = std::fs::remove_file(&temp_exe);
            let _ = proxy.send_event(AppEvent::SettingsStatus(
                "Downloaded update binary was invalid".to_string(),
            ));
            return;
        }

        launch_exe_replacement(&temp_exe, &proxy);
    });
}
