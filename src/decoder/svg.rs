use std::path::Path;

use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg::{Options, Tree};

const MAX_SVG_RASTER_DIM: f32 = 2560.0;

pub fn decode_svg(path: &Path) -> Result<(u32, u32, Vec<u8>), String> {
    let data = std::fs::read(path).map_err(|e| format!("Failed to read SVG: {e}"))?;
    let opt = Options::default();
    let tree = Tree::from_data(&data, &opt).map_err(|e| format!("Invalid SVG: {e}"))?;

    let size = tree.size();
    let scale = (MAX_SVG_RASTER_DIM / size.width().max(size.height()).max(1.0)).min(4.0);
    let width = ((size.width() * scale).ceil() as u32).max(1);
    let height = ((size.height() * scale).ceil() as u32).max(1);

    let mut pixmap = Pixmap::new(width, height).ok_or("Failed to allocate SVG pixmap")?;
    resvg::render(&tree, Transform::from_scale(scale, scale), &mut pixmap.as_mut());

    // tiny-skia produces premultiplied RGBA; un-premultiply for standard alpha blending
    let mut rgba = pixmap.take();
    for px in rgba.chunks_exact_mut(4) {
        let a = px[3] as f32 / 255.0;
        if a > 0.0 && a < 1.0 {
            px[0] = ((px[0] as f32 / a).min(255.0)) as u8;
            px[1] = ((px[1] as f32 / a).min(255.0)) as u8;
            px[2] = ((px[2] as f32 / a).min(255.0)) as u8;
        }
    }

    Ok((width, height, rgba))
}
