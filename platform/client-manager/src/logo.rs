//! The official New World emblem, read from the installed private client.
//! It is never stored in the repository: game assets stay out of git.
use crate::client::{Result, exe};
use std::os::windows::ffi::OsStrExt;
use windows::Win32::{
    Graphics::Gdi::{
        BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS,
        DeleteDC, DeleteObject, GdiFlush, SelectObject,
    },
    UI::WindowsAndMessaging::{DI_NORMAL, DestroyIcon, DrawIconEx, HICON, PrivateExtractIconsW},
};

const SIZE: i32 = 128;

/// RGBA pixels of the emblem, white on transparent, SIZE x SIZE.
#[expect(
    clippy::multiple_unsafe_ops_per_block,
    reason = "one Win32 call sequence under one SAFETY argument"
)]
pub(crate) fn load() -> Result<(u32, Vec<u8>)> {
    let mut path = [0u16; 260];
    let wide: Vec<u16> = exe()?.as_os_str().encode_wide().collect();
    let plain = wide.strip_prefix(&[92, 92, 63, 92]).unwrap_or(&wide); // \\?\
    path.get_mut(..plain.len())
        .filter(|p| p.len() < 259)
        .ok_or("Client path too long")?
        .copy_from_slice(plain);
    let mut icons = [HICON::default()];
    // SAFETY: fixed, terminated path; one icon slot. Every GDI object is released below.
    unsafe {
        if PrivateExtractIconsW(&path, 0, SIZE, SIZE, Some(&mut icons), None, 0) != 1
            || icons[0].is_invalid()
        {
            return Err("The client has no icon".into());
        }
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: 40,
                biWidth: SIZE,
                biHeight: -SIZE,
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        let bitmap = CreateDIBSection(
            None,
            &raw const info,
            DIB_RGB_COLORS,
            &raw mut bits,
            None,
            0,
        )?;
        let dc = CreateCompatibleDC(None);
        let old = SelectObject(dc, bitmap.into());
        let drawn = DrawIconEx(dc, 0, 0, icons[0], SIZE, SIZE, 0, None, DI_NORMAL);
        let _ = GdiFlush();
        let mut rgba =
            std::slice::from_raw_parts(bits.cast::<u8>(), (SIZE * SIZE * 4) as usize).to_vec();
        SelectObject(dc, old);
        let _ = DeleteDC(dc);
        let _ = DeleteObject(bitmap.into());
        let _ = DestroyIcon(icons[0]);
        drawn?;
        // The icon is a white emblem on an opaque black square: its brightness is its shape.
        for pixel in rgba.as_chunks_mut::<4>().0 {
            *pixel = [255, 255, 255, pixel[1]];
        }
        Ok((SIZE as u32, rgba))
    }
}
