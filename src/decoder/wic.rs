use std::path::Path;

#[cfg(target_os = "windows")]
pub fn decode_with_wic(path: &Path) -> Result<(u32, u32, Vec<u8>), String> {
    use windows::core::HSTRING;
    use windows::Win32::Graphics::Imaging::{
        CLSID_WICImagingFactory, GUID_WICPixelFormat32bppRGBA, IWICFormatConverter,
        IWICImagingFactory, WICBitmapDitherTypeNone, WICBitmapPaletteTypeMedianCut,
        WICDecodeMetadataCacheOnDemand,
    };
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED,
    };

    use crate::platform::strip_unc_prefix;

    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }

    let factory: IWICImagingFactory =
        unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) }
            .map_err(|e| format!("WIC init failed: {e}"))?;

    let clean = strip_unc_prefix(path);
    let hpath = HSTRING::from(clean.as_os_str());
    const GENERIC_READ_ACCESS: u32 = 0x8000_0000;

    let decoder = unsafe {
        factory.CreateDecoderFromFilename(
            &hpath,
            None,
            windows::Win32::Foundation::GENERIC_ACCESS_RIGHTS(GENERIC_READ_ACCESS),
            WICDecodeMetadataCacheOnDemand,
        )
    }
    .map_err(|e| format!("WIC cannot decode file: {e}"))?;

    let frame = unsafe { decoder.GetFrame(0) }.map_err(|e| format!("WIC frame error: {e}"))?;
    let mut w = 0u32;
    let mut h = 0u32;
    unsafe { frame.GetSize(&mut w, &mut h) }.map_err(|e| format!("WIC size error: {e}"))?;

    let converter: IWICFormatConverter =
        unsafe { factory.CreateFormatConverter() }.map_err(|e| format!("WIC converter: {e}"))?;

    unsafe {
        converter.Initialize(
            &frame,
            &GUID_WICPixelFormat32bppRGBA,
            WICBitmapDitherTypeNone,
            None,
            0.0,
            WICBitmapPaletteTypeMedianCut,
        )
    }
    .map_err(|e| format!("WIC format convert failed: {e}"))?;

    let stride = w * 4;
    let mut buf = vec![0u8; (stride * h) as usize];
    unsafe { converter.CopyPixels(std::ptr::null(), stride, &mut buf) }
        .map_err(|e| format!("WIC pixel copy failed: {e}"))?;

    Ok((w, h, buf))
}

#[cfg(not(target_os = "windows"))]
pub fn decode_with_wic(_path: &Path) -> Result<(u32, u32, Vec<u8>), String> {
    Err("WIC is only available on Windows".to_string())
}
