use std::path::{Path, PathBuf};

use crate::platform::natural_cmp;

const SUPPORTED_EXTENSIONS: &[&str] = &[
    "png", "jpg", "jpeg", "webp", "bmp", "gif", "tif", "tiff", "tga", "ico", "svg", "exr", "hdr",
    "psd",
];

pub fn is_supported_image(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| SUPPORTED_EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

#[derive(Debug, Clone)]
pub struct DirectoryListing {
    pub files: Vec<PathBuf>,
    pub current_index: usize,
}

/// Scans `target_file`'s parent directory, filters supported images,
/// natural-sorts them, and returns the index of `target_file`.
pub fn scan_directory(target_file: &Path) -> Option<DirectoryListing> {
    let parent = target_file.parent()?;
    let target_canon = std::fs::canonicalize(target_file).unwrap_or_else(|_| target_file.to_path_buf());

    let mut files: Vec<PathBuf> = std::fs::read_dir(parent)
        .ok()?
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|path| path.is_file() && is_supported_image(path))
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
