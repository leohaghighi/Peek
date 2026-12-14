use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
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
    has_audio: bool,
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
            "-show_entries",
            "stream=codec_type,width,height,r_frame_rate:format=duration",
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
    let mut has_audio = false;

    for line in text.lines() {
        if let Some((k, v)) = line.split_once('=') {
            let v = v.trim();
            match k.trim() {
                "codec_type" if v == "audio" => {
                    has_audio = true;
                }
                "width" if width == 0 => {
                    width = v.parse().unwrap_or(0);
                }
                "height" if height == 0 => {
                    height = v.parse().unwrap_or(0);
                }
                "r_frame_rate" => {
                    if let Some((num, den)) = v.split_once('/') {
                        let n: f64 = num.parse().unwrap_or(0.0);
                        let d: f64 = den.parse().unwrap_or(0.0);
                        if d > 0.0 && n > 0.0 {
                            fps = (n / d).clamp(1.0, 120.0);
                        }
                    }
                }
                "duration" => {
                    if let Ok(d) = v.parse::<f64>() {
                        if d > duration {
                            duration = d;
                        }
                    }
                }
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
        has_audio,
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

pub fn extract_video_frame_at_size(
    path: &Path,
    secs: f64,
    width: u32,
    height: u32,
    custom_ffmpeg: Option<&str>,
) -> Result<(u32, u32, Vec<u8>), String> {
    let w = (width.max(2)) & !1;
    let h = (height.max(2)) & !1;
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
    let output = cmd
        .args(["-v", "error", "-ss", &format!("{:.3}", secs.max(0.0)), "-i"])
        .arg(path)
        .args([
            "-vframes",
            "1",
            "-vf",
            &format!("scale={w}:{h}"),
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgba",
            "-",
        ])
        .output()
        .map_err(|e| format!("ffmpeg error: {e}"))?;

    let expected = (w * h * 4) as usize;
    if output.stdout.len() < expected {
        return Err("Empty video frame".to_string());
    }

    Ok((w, h, output.stdout[..expected].to_vec()))
}

pub struct VideoSession {
    pub duration_secs: f64,
    pub fps: f64,
    stop_flag: Arc<AtomicBool>,
    paused: Arc<AtomicBool>,
    volume_bits: Arc<AtomicU32>,
    muted: Arc<AtomicBool>,
    child: Option<Child>,
    audio_child: Option<Child>,
}

impl VideoSession {
    pub fn start(
        path: PathBuf,
        start_secs: f64,
        start_paused: bool,
        initial_volume: f32,
        initial_muted: bool,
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
        cmd.args([
            "-v",
            "error",
            "-re",
            "-ss",
            &format!("{:.3}", start_secs.max(0.0)),
            "-i",
        ])
        .arg(&path)
        .args([
            "-an",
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
        let paused = Arc::new(AtomicBool::new(start_paused));
        let volume_bits = Arc::new(AtomicU32::new(initial_volume.clamp(0.0, 1.0).to_bits()));
        let muted = Arc::new(AtomicBool::new(initial_muted));

        let stop_clone = Arc::clone(&stop_flag);
        let paused_clone = Arc::clone(&paused);
        let fps = meta.fps;
        let duration = meta.duration;
        let vpath = path.clone();
        let vproxy = proxy.clone();

        std::thread::spawn(move || {
            let frame_len = (width * height * 4) as usize;
            let mut buf = vec![0u8; frame_len];
            let mut frame_idx: u64 = 0;

            while !stop_clone.load(Ordering::Relaxed) {
                if stdout.read_exact(&mut buf).is_err() {
                    break;
                }

                if stop_clone.load(Ordering::Relaxed) {
                    break;
                }

                let pts = (start_secs + (frame_idx as f64 / fps)).min(duration.max(0.0));
                frame_idx += 1;

                let _ = vproxy.send_event(AppEvent::VideoFrame(DecodedImage {
                    path: vpath.clone(),
                    width,
                    height,
                    rgba8: Arc::new(buf.clone()),
                    generation,
                    pts_secs: pts,
                }));

                while paused_clone.load(Ordering::Relaxed) {
                    if stop_clone.load(Ordering::Relaxed) {
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(20));
                }
            }
        });

        let mut audio_child = None;
        if meta.has_audio {
            let mut acmd = Command::new(&ffmpeg);
            configure_hidden(&mut acmd);
            acmd.args([
                "-v",
                "error",
                "-re",
                "-ss",
                &format!("{:.3}", start_secs.max(0.0)),
                "-i",
            ])
            .arg(&path)
            .args(["-vn", "-ac", "2", "-ar", "48000", "-f", "f32le", "-"])
            .stdout(Stdio::piped())
            .stderr(Stdio::null());

            if let Ok(mut achild) = acmd.spawn() {
                if let Some(mut astdout) = achild.stdout.take() {
                    let a_stop = Arc::clone(&stop_flag);
                    let a_paused = Arc::clone(&paused);
                    let a_vol = Arc::clone(&volume_bits);
                    let a_muted = Arc::clone(&muted);

                    std::thread::spawn(move || {
                        let Ok((_stream, stream_handle)) = rodio::OutputStream::try_default()
                        else {
                            return;
                        };
                        let Ok(sink) = rodio::Sink::try_new(&stream_handle) else {
                            return;
                        };

                        let sync_sink = |sink: &rodio::Sink| {
                            let is_muted = a_muted.load(Ordering::Relaxed);
                            let vol = if is_muted {
                                0.0
                            } else {
                                f32::from_bits(a_vol.load(Ordering::Relaxed))
                            };
                            sink.set_volume(vol);
                            if a_paused.load(Ordering::Relaxed) {
                                sink.pause();
                            } else {
                                sink.play();
                            }
                        };

                        sync_sink(&sink);

                        const CHUNK_BYTES: usize = 4800 * 4; // 50ms of 48kHz stereo f32
                        let mut abuf = vec![0u8; CHUNK_BYTES];

                        while !a_stop.load(Ordering::Relaxed) {
                            sync_sink(&sink);
                            while a_paused.load(Ordering::Relaxed) {
                                if a_stop.load(Ordering::Relaxed) {
                                    sink.stop();
                                    return;
                                }
                                sync_sink(&sink);
                                std::thread::sleep(Duration::from_millis(20));
                            }

                            while sink.len() > 8 {
                                if a_stop.load(Ordering::Relaxed) {
                                    sink.stop();
                                    return;
                                }
                                sync_sink(&sink);
                                std::thread::sleep(Duration::from_millis(15));
                            }

                            match astdout.read(&mut abuf) {
                                Ok(0) | Err(_) => break,
                                Ok(n) => {
                                    let usable = n - (n % 4);
                                    if usable > 0 {
                                        let samples: Vec<f32> = abuf[..usable]
                                            .chunks_exact(4)
                                            .map(|c| {
                                                f32::from_le_bytes([c[0], c[1], c[2], c[3]])
                                            })
                                            .collect();
                                        sink.append(rodio::buffer::SamplesBuffer::new(
                                            2, 48000, samples,
                                        ));
                                    }
                                }
                            }
                        }
                        sink.stop();
                    });
                }
                audio_child = Some(achild);
            }
        }

        Ok(Self {
            duration_secs: duration,
            fps,
            stop_flag,
            paused,
            volume_bits,
            muted,
            child: Some(child),
            audio_child,
        })
    }

    pub fn toggle_pause(&self) -> bool {
        let was_paused = self.paused.load(Ordering::Relaxed);
        let next = !was_paused;
        self.paused.store(next, Ordering::Relaxed);
        next
    }

    pub fn set_paused(&self, p: bool) {
        self.paused.store(p, Ordering::Relaxed);
    }

    pub fn is_paused(&self) -> bool {
        self.paused.load(Ordering::Relaxed)
    }

    pub fn set_volume(&self, volume: f32, muted: bool) {
        self.volume_bits
            .store(volume.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
        self.muted.store(muted, Ordering::Relaxed);
    }

    pub fn stop(&mut self) {
        self.stop_flag.store(true, Ordering::SeqCst);
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        if let Some(mut achild) = self.audio_child.take() {
            let _ = achild.kill();
            let _ = achild.wait();
        }
    }
}

impl Drop for VideoSession {
    fn drop(&mut self) {
        self.stop();
    }
}
