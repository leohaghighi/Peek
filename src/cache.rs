use std::path::{Path, PathBuf};

use crate::decoder::DecodedImage;
use crate::renderer::GpuImage;

pub struct CacheEntry {
    pub path: PathBuf,
    pub gpu_image: GpuImage,
}

/// 3-slot cache (`prev`, `current`, `next`) so arrow-key stepping is instantaneous.
pub struct ThreeSlotCache {
    pub prev: Option<CacheEntry>,
    pub current: Option<CacheEntry>,
    pub next: Option<CacheEntry>,
}

impl ThreeSlotCache {
    pub fn new() -> Self {
        Self {
            prev: None,
            current: None,
            next: None,
        }
    }

    pub fn clear(&mut self) {
        self.prev = None;
        self.current = None;
        self.next = None;
    }

    pub fn contains(&self, path: &Path) -> bool {
        self.prev.as_ref().is_some_and(|e| e.path == path)
            || self.current.as_ref().is_some_and(|e| e.path == path)
            || self.next.as_ref().is_some_and(|e| e.path == path)
    }

    /// Shifts slots right when moving to the next image.
    pub fn step_forward(&mut self) {
        self.prev = self.current.take();
        self.current = self.next.take();
    }

    /// Shifts slots left when moving to the previous image.
    pub fn step_backward(&mut self) {
        self.next = self.current.take();
        self.current = self.prev.take();
    }

    pub fn insert(
        &mut self,
        decoded: DecodedImage,
        gpu_image: GpuImage,
        prev_path: Option<&Path>,
        curr_path: Option<&Path>,
        next_path: Option<&Path>,
    ) {
        let entry = CacheEntry {
            path: decoded.path,
            gpu_image,
        };

        if curr_path.is_some_and(|p| p == entry.path) {
            self.current = Some(entry);
        } else if next_path.is_some_and(|p| p == entry.path) {
            self.next = Some(entry);
        } else if prev_path.is_some_and(|p| p == entry.path) {
            self.prev = Some(entry);
        }
    }
}
