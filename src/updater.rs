use std::io::{Cursor, Read};
use std::path::PathBuf;
use winit::event_loop::EventLoopProxy;

use crate::app::AppEvent;
use crate::decoder::video::local_ffmpeg_dir;

pub fn download_ffmpeg_async(proxy: EventLoopProxy<AppEvent>) {
    std::thread::spawn(move || {
        let _ = proxy.send_event(AppEvent::SettingsStatus(
            "Downloading FFmpeg essentials…".to_string(),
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

        let mut bytes = Vec::new();
        if let Err(e) = resp.into_body().into_reader().read_to_end(&mut bytes) {
            let _ = proxy.send_event(AppEvent::SettingsStatus(format!("Read error: {e}")));
            return;
        }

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
                    let out_path = dest_dir.join(fname);
                    if let Ok(mut out) = std::fs::File::create(&out_path) {
                        if std::io::copy(&mut file, &mut out).is_ok() {
                            extracted += 1;
                        }
                    }
                }
            }
        }

        if extracted >= 2 {
            let _ = proxy.send_event(AppEvent::SettingsStatus(
                "FFmpeg installed & updated!".to_string(),
            ));
        } else {
            let _ = proxy.send_event(AppEvent::SettingsStatus(
                "FFmpeg archive missing binaries".to_string(),
            ));
        }
    });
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

        if latest.is_empty() || latest == current {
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
            "Downloading Peek v{latest}…"
        )));

        if let Ok(dl_resp) = ureq::get(&dl_url).call() {
            let installer_path = std::env::temp_dir().join("Peek-Setup-x64.exe");
            if let Ok(mut out) = std::fs::File::create(&installer_path) {
                let mut reader = dl_resp.into_body().into_reader();
                if std::io::copy(&mut reader, &mut out).is_ok() {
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
