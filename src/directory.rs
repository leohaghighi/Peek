use std::path::{Path, PathBuf};

use crate::decoder::video::is_video_file;
use crate::platform::{natural_cmp, strip_unc_prefix};

const IMAGE_EXTENSIONS: &[&str] = &[
    "png", "jpg", "jpeg", "webp", "bmp", "gif", "tif", "tiff", "tga", "ico", "svg", "exr", "hdr",
    "psd", "qoi", "pnm", "pbm", "pgm", "ppm", "pam", "ff", "dds", "jxr", "wdp", "hdp", "heic",
    "heif", "avif", "dng", "cr2", "nef", "arw", "rw2", "orf", "raw",
];

pub fn is_supported_media(path: &Path, images_only: bool) -> bool {
    if is_video_file(path) {
        return !images_only;
    }
    path.extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| IMAGE_EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

#[derive(Debug, Clone)]
pub struct DirectoryListing {
    pub files: Vec<PathBuf>,
    pub current_index: usize,
}

pub fn scan_directory(target_file: &Path, images_only: bool) -> Option<DirectoryListing> {
    let clean_target = strip_unc_prefix(target_file);
    let parent = clean_target.parent()?;
    let target_canon =
        std::fs::canonicalize(&clean_target).unwrap_or_else(|_| clean_target.clone());

    let mut files: Vec<PathBuf> = std::fs::read_dir(parent)
        .ok()?
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|path| path.is_file() && is_supported_media(path, images_only))
        .collect();

    files.sort_by(|a, b| {
        let name_a = a.file_name().and_then(|n| n.to_str()).unwrap_or("");
        let name_b = b.file_name().and_then(|n| n.to_str()).unwrap_or("");
        natural_cmp(name_a, name_b)
    });

    if files.is_empty() {
        return None;
    }

    let current_index = files
        .iter()
        .position(|p| std::fs::canonicalize(p).unwrap_or_else(|_| p.clone()) == target_canon)
        .unwrap_or(0);

    Some(DirectoryListing {
        files,
        current_index,
    })
}
