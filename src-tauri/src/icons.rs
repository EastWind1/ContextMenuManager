//! Extracts Windows shell / file icons and converts them to PNG data URLs.
//!
//! Icons are chosen from the most specific source available:
//! 1. an explicit `Icon` registry value (for shell items),
//! 2. the CLSID `DefaultIcon` (for shell extension handlers),
//! 3. the associated executable / DLL,
//! 4. a generic icon based on the item kind.

use std::ffi::c_void;
use std::io::Cursor;
use std::mem::size_of;
use std::path::{Path, PathBuf};

use base64::{Engine as _, engine::general_purpose::STANDARD};
use image::{ImageFormat, RgbaImage};
use windows_sys::Win32::Graphics::Gdi::{
    BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC,
    DeleteObject, GetDIBits, GetObjectW, HBITMAP, HGDIOBJ,
};
use windows_sys::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_NORMAL, FILE_FLAGS_AND_ATTRIBUTES,
};
use windows_sys::Win32::UI::Shell::{
    SHDefExtractIconW, SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON, SHGFI_USEFILEATTRIBUTES,
    SHGetFileInfoW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, HICON, ICONINFO};

use crate::registry::{self, classes_candidates};
use crate::scan::{IconHint, ItemKind};
use crate::winutil;

const ICON_SIZE: u32 = 48;

/// Build a `data:image/png;base64,...` URL for the given icon hint.
pub fn data_url(hint: &IconHint) -> Option<String> {
    let image = load(hint)?;
    encode_png(image)
}

pub fn hint_key(hint: &IconHint) -> String {
    if let Some(icon) = hint
        .icon
        .as_deref()
        .filter(|value| !value.trim().is_empty())
    {
        return format!("icon:{icon}");
    }
    if let Some(guid) = hint
        .guid
        .as_deref()
        .filter(|value| !value.trim().is_empty())
    {
        return format!("guid:{guid}");
    }
    if let Some(path) = &hint.file_path {
        return format!("file:{}", path.display());
    }
    if let Some(command) = hint
        .command
        .as_deref()
        .filter(|value| !value.trim().is_empty())
    {
        return format!("command:{command}");
    }
    format!("kind:{:?}:{}", hint.kind, hint.key_name)
}

struct IconImage {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

fn encode_png(image: IconImage) -> Option<String> {
    let rgba = RgbaImage::from_raw(image.width, image.height, image.rgba)?;
    let mut buffer = Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(rgba)
        .write_to(&mut buffer, ImageFormat::Png)
        .ok()?;
    Some(format!(
        "data:image/png;base64,{}",
        STANDARD.encode(buffer.into_inner())
    ))
}

fn load(hint: &IconHint) -> Option<IconImage> {
    if let Some(icon) = hint
        .icon
        .as_deref()
        .filter(|value| !value.trim().is_empty())
    {
        if let Some(request) = parse_icon_location(icon) {
            if let Some(image) = extract_icon(&request.file, request.index) {
                return Some(image);
            }
        }
    }
    if let Some(guid) = hint
        .guid
        .as_deref()
        .filter(|value| !value.trim().is_empty())
    {
        if let Some(request) = clsid_icon(guid) {
            if let Some(image) = extract_icon(&request.file, request.index) {
                return Some(image);
            }
        }
    }
    if let Some(path) = &hint.file_path {
        if let Some(image) = extract_icon(path, 0) {
            return Some(image);
        }
    }
    if let Some(command) = hint.command.as_deref() {
        if let Some(path) = winutil::extract_file_path(command) {
            if let Some(image) = extract_icon(&path, 0) {
                return Some(image);
            }
        }
    }
    fallback_icon(hint.kind)
}

struct IconRequest {
    file: PathBuf,
    index: i32,
}

fn parse_icon_location(value: &str) -> Option<IconRequest> {
    let value = winutil::expand_env(value.trim().trim_matches('"').trim_start_matches('@'));
    if value.trim().is_empty() {
        return None;
    }
    let (file, index) = match value.rsplit_once(',') {
        Some((file, index)) if index.trim().parse::<i32>().is_ok() => {
            (file.trim(), index.trim().parse::<i32>().ok()?)
        }
        _ => (value.trim(), 0),
    };
    let file = file.trim().trim_matches('"');
    if file.is_empty() {
        return None;
    }
    Some(IconRequest {
        file: PathBuf::from(file),
        index,
    })
}

fn clsid_icon(guid: &str) -> Option<IconRequest> {
    let relative = format!("CLSID\\{guid}\\DefaultIcon");
    for candidate in classes_candidates(&relative) {
        let Some(key) = candidate.open_read() else {
            continue;
        };
        let Some(value) = registry::get_string(&key, "") else {
            continue;
        };
        if let Some(request) = parse_icon_location(&value) {
            return Some(request);
        }
    }
    None
}

/// Resolve bare file names such as `shell32.dll` that appear in some `Icon`
/// values.  `SHDefExtractIconW` does not search the system directories itself.
fn resolve_file(file: &Path) -> Option<PathBuf> {
    if file.is_file() {
        return Some(file.to_path_buf());
    }
    let name = file.file_name()?;
    if file.parent().map(|parent| parent.as_os_str().is_empty()) == Some(false) {
        return None;
    }
    let root = std::env::var_os("SystemRoot")?;
    for folder in ["System32", "SysWOW64"] {
        let candidate = PathBuf::from(&root).join(folder).join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn extract_icon(file: &Path, index: i32) -> Option<IconImage> {
    let resolved = resolve_file(file);
    let file = resolved.as_deref().unwrap_or(file);
    let extension = file
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let is_resource = matches!(
        extension.as_str(),
        "exe" | "dll" | "ico" | "cpl" | "ocx" | "sys" | "mun" | "icl" | "scr"
    );

    if index == 0 && extension == "png" {
        if let Some(image) = image_file(file) {
            return Some(image);
        }
    }

    if is_resource || index != 0 {
        if let Some(image) = shdef_extract(file, index) {
            return Some(image);
        }
    }
    if let Some(image) = shell_file_icon(file, 0, false) {
        return Some(image);
    }
    if index != 0 {
        if let Some(image) = shdef_extract(file, 0) {
            return Some(image);
        }
    }
    // Missing files still get a useful generic icon based on their extension.
    if !file.is_file() {
        return shell_file_icon(file, FILE_ATTRIBUTE_NORMAL, true);
    }
    None
}

fn image_file(file: &Path) -> Option<IconImage> {
    let bytes = std::fs::read(file).ok()?;
    let image = image::load_from_memory(&bytes).ok()?;
    let rgba = image.thumbnail(ICON_SIZE, ICON_SIZE).into_rgba8();
    let (width, height) = rgba.dimensions();
    Some(IconImage {
        width,
        height,
        rgba: rgba.into_raw(),
    })
}

fn shdef_extract(file: &Path, index: i32) -> Option<IconImage> {
    let wide = winutil::to_wide(file.as_os_str());
    let mut icon: HICON = std::ptr::null_mut();
    let sizes = ICON_SIZE | (16 << 16);
    let result = unsafe {
        SHDefExtractIconW(
            wide.as_ptr(),
            index,
            0,
            &mut icon,
            std::ptr::null_mut(),
            sizes,
        )
    };
    if result < 0 || icon.is_null() {
        return None;
    }
    let image = unsafe { icon_to_image(icon) };
    unsafe {
        DestroyIcon(icon);
    }
    image
}

fn shell_file_icon(path: &Path, attributes: u32, use_attributes: bool) -> Option<IconImage> {
    let wide = winutil::to_wide(path.as_os_str());
    let mut info: SHFILEINFOW = unsafe { std::mem::zeroed() };
    let mut flags = SHGFI_ICON | SHGFI_LARGEICON;
    if use_attributes {
        flags |= SHGFI_USEFILEATTRIBUTES;
    }
    let result = unsafe {
        SHGetFileInfoW(
            wide.as_ptr(),
            attributes as FILE_FLAGS_AND_ATTRIBUTES,
            &mut info,
            size_of::<SHFILEINFOW>() as u32,
            flags,
        )
    };
    if result == 0 || info.hIcon.is_null() {
        return None;
    }
    let image = unsafe { icon_to_image(info.hIcon) };
    unsafe {
        DestroyIcon(info.hIcon);
    }
    image
}

fn fallback_icon(kind: ItemKind) -> Option<IconImage> {
    // Resource ids follow the original C# implementation (imageres.dll):
    // -3 folder, -15 generic executable, -19 file, -67 system file.
    match kind {
        ItemKind::Shell | ItemKind::OpenWith => system_icon(-15)
            .or_else(|| shell_file_icon(Path::new("file.exe"), FILE_ATTRIBUTE_NORMAL, true)),
        ItemKind::ShellEx | ItemKind::Rule => system_icon(-67)
            .or_else(|| shell_file_icon(Path::new("file.exe"), FILE_ATTRIBUTE_NORMAL, true)),
        ItemKind::NewItem | ItemKind::FileLink | ItemKind::WinX => system_icon(-19)
            .or_else(|| shell_file_icon(Path::new("file.txt"), FILE_ATTRIBUTE_NORMAL, true)),
        ItemKind::WinXGroup | ItemKind::Jump => system_icon(-3)
            .or_else(|| shell_file_icon(Path::new("folder"), FILE_ATTRIBUTE_DIRECTORY, true)),
        ItemKind::Packaged => system_icon(-15)
            .or_else(|| shell_file_icon(Path::new("file.exe"), FILE_ATTRIBUTE_NORMAL, true)),
    }
}

fn system_icon(resource: i32) -> Option<IconImage> {
    let path = std::env::var_os("SystemRoot")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("C:\\Windows"))
        .join("System32\\imageres.dll");
    shdef_extract(&path, resource)
}

unsafe fn icon_to_image(icon: HICON) -> Option<IconImage> {
    unsafe {
        let mut info: ICONINFO = std::mem::zeroed();
        if GetIconInfo(icon, &mut info) == 0 {
            return None;
        }
        let image = if info.hbmColor.is_null() {
            None
        } else {
            bitmap_to_image(info.hbmColor, info.hbmMask)
        };
        if !info.hbmColor.is_null() {
            DeleteObject(info.hbmColor as HGDIOBJ);
        }
        if !info.hbmMask.is_null() {
            DeleteObject(info.hbmMask as HGDIOBJ);
        }
        image
    }
}

unsafe fn bitmap_to_image(color: HBITMAP, mask: HBITMAP) -> Option<IconImage> {
    unsafe {
        let mut bitmap: BITMAP = std::mem::zeroed();
        if GetObjectW(
            color as HGDIOBJ,
            size_of::<BITMAP>() as i32,
            &mut bitmap as *mut _ as *mut c_void,
        ) == 0
        {
            return None;
        }
        let width = bitmap.bmWidth;
        let height = bitmap.bmHeight;
        if width <= 0 || height <= 0 || width > 512 || height > 512 {
            return None;
        }

        let mut header: BITMAPINFO = std::mem::zeroed();
        header.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        header.bmiHeader.biWidth = width;
        header.bmiHeader.biHeight = -height;
        header.bmiHeader.biPlanes = 1;
        header.bmiHeader.biBitCount = 32;
        header.bmiHeader.biCompression = BI_RGB;

        let mut pixels = vec![0u8; width as usize * height as usize * 4];
        if !read_dibits(color, height, &mut header, &mut pixels) {
            return None;
        }

        // Modern shell icons carry a real alpha channel.  Legacy icons rely on the
        // monochrome AND mask, which has to be applied manually.
        let has_alpha = pixels.chunks_exact(4).any(|pixel| pixel[3] != 0);
        if !has_alpha {
            let mut mask_header: BITMAPINFO = std::mem::zeroed();
            mask_header.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
            mask_header.bmiHeader.biWidth = width;
            mask_header.bmiHeader.biHeight = -height;
            mask_header.bmiHeader.biPlanes = 1;
            mask_header.bmiHeader.biBitCount = 32;
            mask_header.bmiHeader.biCompression = BI_RGB;
            let mut mask_pixels = vec![0u8; width as usize * height as usize * 4];
            if !mask.is_null() && read_dibits(mask, height, &mut mask_header, &mut mask_pixels) {
                for (pixel, mask_pixel) in
                    pixels.chunks_exact_mut(4).zip(mask_pixels.chunks_exact(4))
                {
                    let transparent = mask_pixel[0] > 127;
                    pixel[3] = if transparent { 0 } else { 255 };
                }
            } else {
                for pixel in pixels.chunks_exact_mut(4) {
                    pixel[3] = 255;
                }
            }
        }

        // GetDIBits returns BGRA.
        for pixel in pixels.chunks_exact_mut(4) {
            pixel.swap(0, 2);
        }
        Some(IconImage {
            width: width as u32,
            height: height as u32,
            rgba: pixels,
        })
    }
}

unsafe fn read_dibits(
    bitmap: HBITMAP,
    height: i32,
    header: &mut BITMAPINFO,
    buffer: &mut [u8],
) -> bool {
    unsafe {
        let dc = CreateCompatibleDC(std::ptr::null_mut());
        if dc.is_null() {
            return false;
        }
        let copied = GetDIBits(
            dc,
            bitmap,
            0,
            height as u32,
            buffer.as_mut_ptr() as *mut c_void,
            header,
            DIB_RGB_COLORS,
        );
        DeleteDC(dc);
        copied != 0
    }
}
