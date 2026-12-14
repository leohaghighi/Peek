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

fn find_tool(name: &str) -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let candidate = dir.join(name);
            if candidate.exists() {
                return candidate;
            }
        }
    }
    PathBuf::from(name)
}

fn configure_hidden(cmd: &mut Command) {
    #[cfg(target_os = "windows")]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(target_os = "windows"))]
    let _ = cmd;
}

fn probe_video_dimensions(path: &Path) -> Result<(u32, u32), String> {
    let ffprobe = find_tool(if cfg!(target_os = "windows") {
        "ffprobe.exe"
    } else {
        "ffprobe"
    });

    let mut cmd = Command::new(&ffprobe);
    configure_hidden(&mut cmd);
    let output = cmd
        .args([
            "-v",
            "error",
            "-select_streams",
            "v:0",
            "-show_entries",
            "stream=width,height",
            "-of",
            "csv=p=0:s=x",
        ])
        .arg(path)
        .output()
        .map_err(|_| {
            "Video requires ffmpeg.exe & ffprobe.exe next to peek.exe (or install via Peek Setup)"
                .to_string()
        })?;

    if !output.status.success() {
        return Err("Failed to probe video stream".to_string());
    }

    let text = String::from_utf8_lossy(&output.stdout);
    let mut parts = text.trim().split('x');
    let w: u32 = parts
        .next()
        .and_then(|s| s.parse().ok())
        .ok_or("Invalid video width")?;
    let h: u32 = parts
        .next()
        .and_then(|s| s.parse().ok())
        .ok_or("Invalid video height")?;

    Ok((w.max(1), h.max(1)))
}

pub fn extract_video_thumbnail(
    path: &Path,
    max_w: u32,
    max_h: u32,
) -> Result<(u32, u32, Vec<u8>), String> {
    let (vw, vh) = probe_video_dimensions(path)?;
    let scale = (max_w as f32 / vw as f32).min(max_h as f32 / vh as f32).min(1.0);
    let tw = ((vw as f32 * scale).round() as u32).max(1);
    let th = ((vh as f32 * scale).round() as u32).max(1);

    let ffmpeg = find_tool(if cfg!(target_os = "windows") {
        "ffmpeg.exe"
    } else {
        "ffmpeg"
    });

    let mut cmd = Command::new(&ffmpeg);
    configure_hidden(&mut cmd);
    let output = cmd
        .args(["-v", "error", "-ss", "0.5", "-i"])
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
        .map_err(|e| format!("ffmpeg thumbnail error: {e}"))?;

    let expected = (tw * th * 4) as usize;
    if output.stdout.len() < expected {
        return Err("Empty video thumbnail".to_string());
    }

    Ok((tw, th, output.stdout[..expected].to_vec()))
}

pub struct VideoSession {
    stop_flag: Arc<AtomicBool>,
    paused: Arc<AtomicBool>,
    child: Option<Child>,
}

impl VideoSession {
    pub fn start(
        path: PathBuf,
        generation: u64,
        proxy: EventLoopProxy<AppEvent>,
    ) -> Result<Self, String> {
        let (orig_w, orig_h) = probe_video_dimensions(&path)?;

        // Cap live raw pipe at 1920px max edge for smooth 60fps CPU->GPU streaming
        let scale = (1920.0 / orig_w.max(orig_h) as f32).min(1.0);
        let width = ((orig_w as f32 * scale).round() as u32).max(2) & !1;
        let height = ((orig_h as f32 * scale).round() as u32).max(2) & !1;

        let ffmpeg = find_tool(if cfg!(target_os = "windows") {
            "ffmpeg.exe"
        } else {
            "ffmpeg"
        });

        let mut cmd = Command::new(&ffmpeg);
        configure_hidden(&mut cmd);
        cmd.args(["-v", "error", "-re", "-stream_loop", "-1", "-i"])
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
            "Video requires ffmpeg.exe next to peek.exe (or install via Peek Setup)".to_string()
        })?;

        let mut stdout = child.stdout.take().ok_or("Failed to capture ffmpeg stdout")?;
        let stop_flag = Arc::new(AtomicBool::new(false));
        let paused = Arc::new(AtomicBool::new(false));

        let stop_clone = Arc::clone(&stop_flag);
        let paused_clone = Arc::clone(&paused);

        std::thread::spawn(move || {
            let frame_len = (width * height * 4) as usize;
            let mut buf = vec![0u8; frame_len];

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

                let _ = proxy.send_event(AppEvent::VideoFrame(DecodedImage {
                    path: path.clone(),
                    width,
                    height,
                    rgba8: Arc::new(buf.clone()),
                    generation,
                }));
            }
        });

        Ok(Self {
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
