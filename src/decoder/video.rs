use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use winit::event_loop::EventLoopProxy;

use crate::app::AppEvent;
use crate::decoder::DecodedImage;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;
#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const VIDEO_EXTENSIONS: &[&str] = &["mp4", "mkv", "mov", "avi", "webm", "wmv", "m4v"];

pub fn is_video_file(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| VIDEO_EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

pub fn local_ffmpeg_dir() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA")
        .or_else(|| std::env::var_os("HOME"))
        .map(|d| PathBuf::from(d).join("Peek").join("ffmpeg"))
}

pub fn resolve_tool(name: &str, custom_ffmpeg: Option<&str>) -> PathBuf {
    if let Some(custom) = custom_ffmpeg {
        let p = PathBuf::from(custom);
        if p.is_file() {
            if name.starts_with("ffmpeg") {
                return p;
            }
            if let Some(dir) = p.parent() {
                let probe = dir.join(name);
                if probe.is_file() {
                    return probe;
                }
            }
        } else if p.is_dir() {
            let candidate = p.join(name);
            if candidate.is_file() {
                return candidate;
            }
        }
    }

    if let Some(dir) = local_ffmpeg_dir() {
        let candidate = dir.join(name);
        if candidate.is_file() {
            return candidate;
        }
    }

    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let candidate = dir.join(name);
            if candidate.is_file() {
                return candidate;
            }
        }
    }

    PathBuf::from(name)
}

pub fn configure_hidden(cmd: &mut Command) {
    #[cfg(target_os = "windows")]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(target_os = "windows"))]
    let _ = cmd;
}

pub fn verify_ffmpeg(path: &Path) -> bool {
    let mut cmd = Command::new(path);
    configure_hidden(&mut cmd);
    cmd.arg("-version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

pub fn delete_internal_ffmpeg() {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let _ = std::fs::remove_file(dir.join("ffmpeg.exe"));
            let _ = std::fs::remove_file(dir.join("ffprobe.exe"));
        }
    }
    if let Some(dir) = local_ffmpeg_dir() {
        let _ = std::fs::remove_file(dir.join("ffmpeg.exe"));
        let _ = std::fs::remove_file(dir.join("ffprobe.exe"));
    }
}

struct VideoMeta {
    width: u32,
    height: u32,
    fps: f64,
    duration: f64,
}

fn probe_video_meta(path: &Path, custom_ffmpeg: Option<&str>) -> Result<VideoMeta, String> {
    let ffprobe = resolve_tool(
        if cfg!(target_os = "windows") {
            "ffprobe.exe"
        } else {
            "ffprobe"
        },
        custom_ffmpeg,
    );

    let mut cmd = Command::new(&ffprobe);
    configure_hidden(&mut cmd);
    let output = cmd
        .args([
            "-v",
            "error",
            "-select_streams",
            "v:0",
            "-show_entries",
            "stream=width,height,r_frame_rate:format=duration",
            "-of",
            "default=noprint_wrappers=1",
        ])
        .arg(path)
        .output()
        .map_err(|_| {
            "Video requires ffmpeg.exe & ffprobe.exe (set in Settings or install via Peek Setup)"
                .to_string()
        })?;

    if !output.status.success() {
        return Err("Failed to probe video stream".to_string());
    }

    let text = String::from_utf8_lossy(&output.stdout);
    let mut width = 0u32;
    let mut height = 0u32;
    let mut fps = 30.0_f64;
    let mut duration = 0.0_f64;

    for line in text.lines() {
        if let Some((k, v)) = line.split_once('=') {
            match k.trim() {
                "width" => width = v.trim().parse().unwrap_or(0),
                "height" => height = v.trim().parse().unwrap_or(0),
                "r_frame_rate" => {
                    if let Some((num, den)) = v.trim().split_once('/') {
                        let n: f64 = num.parse().unwrap_or(30.0);
                        let d: f64 = den.parse().unwrap_or(1.0);
                        if d > 0.0 && n > 0.0 {
                            fps = (n / d).clamp(1.0, 120.0);
                        }
                    }
                }
                "duration" => duration = v.trim().parse().unwrap_or(0.0),
                _ => {}
            }
        }
    }

    if width == 0 || height == 0 {
        return Err("Invalid video dimensions".to_string());
    }

    Ok(VideoMeta {
        width,
        height,
        fps,
        duration,
    })
}

pub fn decode_image_via_ffmpeg(
    path: &Path,
    custom_ffmpeg: Option<&str>,
) -> Result<(u32, u32, Vec<u8>), String> {
    let meta = probe_video_meta(path, custom_ffmpeg)?;
    extract_video_thumbnail(path, meta.width, meta.height, custom_ffmpeg)
}

pub fn extract_video_thumbnail(
    path: &Path,
    max_w: u32,
    max_h: u32,
    custom_ffmpeg: Option<&str>,
) -> Result<(u32, u32, Vec<u8>), String> {
    let meta = probe_video_meta(path, custom_ffmpeg)?;
    let scale = (max_w as f32 / meta.width as f32)
        .min(max_h as f32 / meta.height as f32)
        .min(1.0);
    let tw = ((meta.width as f32 * scale).round() as u32).max(1);
    let th = ((meta.height as f32 * scale).round() as u32).max(1);

    let ffmpeg = resolve_tool(
        if cfg!(target_os = "windows") {
            "ffmpeg.exe"
        } else {
            "ffmpeg"
        },
        custom_ffmpeg,
    );

    let expected = (tw * th * 4) as usize;
    for ss in ["0.5", "0.0"] {
        let mut cmd = Command::new(&ffmpeg);
        configure_hidden(&mut cmd);
        let output = cmd
            .args(["-v", "error", "-ss", ss, "-i"])
            .arg(path)
            .args([
                "-vframes",
                "1",
                "-vf",
                &format!("scale={tw}:{th}"),
                "-f",
                "rawvideo",
                "-pix_fmt",
                "rgba",
                "-",
            ])
            .output()
            .map_err(|e| format!("ffmpeg error: {e}"))?;

        if output.stdout.len() >= expected {
            return Ok((tw, th, output.stdout[..expected].to_vec()));
        }
    }

    Err("Empty video frame".to_string())
}

pub struct VideoSession {
    pub duration_secs: f64,
    stop_flag: Arc<AtomicBool>,
    paused: Arc<AtomicBool>,
    child: Option<Child>,
}

impl VideoSession {
    pub fn start(
        path: PathBuf,
        start_secs: f64,
        generation: u64,
        custom_ffmpeg: Option<&str>,
        proxy: EventLoopProxy<AppEvent>,
    ) -> Result<Self, String> {
        let meta = probe_video_meta(&path, custom_ffmpeg)?;
        let scale = (1920.0 / meta.width.max(meta.height) as f32).min(1.0);
        let width = ((meta.width as f32 * scale).round() as u32).max(2) & !1;
        let height = ((meta.height as f32 * scale).round() as u32).max(2) & !1;

        let ffmpeg = resolve_tool(
            if cfg!(target_os = "windows") {
                "ffmpeg.exe"
            } else {
                "ffmpeg"
            },
            custom_ffmpeg,
        );

        let mut cmd = Command::new(&ffmpeg);
        configure_hidden(&mut cmd);
        cmd.args(["-v", "error", "-re", "-ss", &format!("{start_secs:.2}"), "-i"])
            .arg(&path)
            .args([
                "-vf",
                &format!("scale={width}:{height}"),
                "-f",
                "rawvideo",
                "-pix_fmt",
                "rgba",
                "-",
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::null());

        let mut child = cmd.spawn().map_err(|_| {
            "Video requires ffmpeg.exe (set in Settings or install via Peek Setup)".to_string()
        })?;

        let mut stdout = child.stdout.take().ok_or("Failed to capture ffmpeg stdout")?;
        let stop_flag = Arc::new(AtomicBool::new(false));
        let paused = Arc::new(AtomicBool::new(false));

        let stop_clone = Arc::clone(&stop_flag);
        let paused_clone = Arc::clone(&paused);
        let fps = meta.fps;
        let duration = meta.duration;

        std::thread::spawn(move || {
            let frame_len = (width * height * 4) as usize;
            let mut buf = vec![0u8; frame_len];
            let mut frame_idx: u64 = 0;

            while !stop_clone.load(Ordering::Relaxed) {
                while paused_clone.load(Ordering::Relaxed) {
                    if stop_clone.load(Ordering::Relaxed) {
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(25));
                }

                if stdout.read_exact(&mut buf).is_err() {
                    break;
                }

                if stop_clone.load(Ordering::Relaxed) {
                    break;
                }

                let pts = (start_secs + (frame_idx as f64 / fps)).min(duration.max(0.0));
                frame_idx += 1;

                let _ = proxy.send_event(AppEvent::VideoFrame(DecodedImage {
                    path: path.clone(),
                    width,
                    height,
                    rgba8: Arc::new(buf.clone()),
                    generation,
                    pts_secs: pts,
                }));
            }
        });

        Ok(Self {
            duration_secs: duration,
            stop_flag,
            paused,
            child: Some(child),
        })
    }

    pub fn toggle_pause(&self) -> bool {
        let was_paused = self.paused.load(Ordering::Relaxed);
        let next = !was_paused;
        self.paused.store(next, Ordering::Relaxed);
        next
    }

    pub fn is_paused(&self) -> bool {
        self.paused.load(Ordering::Relaxed)
    }

    pub fn stop(&mut self) {
        self.stop_flag.store(true, Ordering::SeqCst);
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

impl Drop for VideoSession {
    fn drop(&mut self) {
        self.stop();
    }
}
