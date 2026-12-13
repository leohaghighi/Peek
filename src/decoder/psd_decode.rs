use std::path::Path;

use psd::Psd;

pub fn decode_psd(path: &Path) -> Result<(u32, u32, Vec<u8>), String> {
    let bytes = std::fs::read(path).map_err(|e| format!("Failed to read PSD: {e}"))?;
    let psd = Psd::from_bytes(&bytes).map_err(|e| format!("Failed to parse PSD: {e:?}"))?;

    let width = psd.width();
    let height = psd.height();
    let rgba8 = psd.rgba();

    Ok((width, height, rgba8))
}
