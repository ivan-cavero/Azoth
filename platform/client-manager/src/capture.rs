use crate::{
    client::{self, Result, Slot},
    control::now_ms,
};
use std::{
    sync::atomic::{AtomicU64, Ordering::Relaxed},
    time::{Duration, Instant},
};
use windows::Win32::{
    Foundation::RECT,
    Graphics::Gdi::{
        BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS,
        DeleteDC, DeleteObject, GdiFlush, SelectObject,
    },
    Storage::Xps::{PRINT_WINDOW_FLAGS, PrintWindow},
    UI::WindowsAndMessaging::{GetClientRect, IsIconic},
};

pub(crate) struct Frame {
    pub width: u32,
    pub height: u32,
    pub bytes: Vec<u8>,
}

fn first_frame<T>(mut read: impl FnMut() -> Result<T>) -> Result<T> {
    for _ in 0..4 {
        match read() {
            Err(e)
                if e.downcast_ref::<std::io::Error>()
                    .is_some_and(|e| e.kind() == std::io::ErrorKind::WouldBlock) =>
            {
                std::thread::sleep(std::time::Duration::from_millis(250));
            }
            result => return result,
        }
    }
    read()
}

pub(crate) fn capture(slot: Slot) -> Result<String> {
    first_frame(|| capture_once(slot))
}
fn capture_once(slot: Slot) -> Result<String> {
    client::window(slot, |hwnd, run, _| {
        read_window(hwnd, |w, h, raw| {
            let stamp = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_millis();
            let path = run.join(format!("{stamp}.png"));
            image::write(&path, w, h, raw)?;
            Ok(path.display().to_string())
        })
    })
}

#[cfg(test)]
pub(crate) fn save(hwnd: windows::Win32::Foundation::HWND, path: &std::path::Path) -> Result<()> {
    read_window(hwnd, |w, h, raw| image::write(path, w, h, raw))
}

/// A small version of a saved capture.
pub(crate) fn load(path: &std::path::Path) -> Result<Frame> {
    let (w, h, pixels) = image::read(path)?;
    thumbnail(w, h, &pixels)
}

/// Reads and writes pictures with GDI+, which is part of Windows.
pub(crate) mod image {
    use crate::client::Result;
    use std::{os::windows::ffi::OsStrExt, path::Path, sync::OnceLock};
    use windows::{
        Win32::Graphics::GdiPlus::{
            BitmapData, EncoderParameter, EncoderParameterValueTypeLong, EncoderParameters,
            EncoderQuality, GdipBitmapLockBits, GdipBitmapUnlockBits, GdipCreateBitmapFromFile,
            GdipCreateBitmapFromScan0, GdipDisposeImage, GdipGetImageHeight, GdipGetImageThumbnail,
            GdipGetImageWidth, GdipSaveImageToFile, GdiplusStartup, GdiplusStartupInput, GpBitmap,
            GpImage, ImageLockModeRead, ImageLockModeUserInputBuf, Ok, Rect, Status,
        },
        core::{GUID, PCWSTR},
    };

    const PNG: GUID = GUID::from_u128(0x557cf406_1a04_11d3_9a73_0000f81ef32e);
    const JPEG: GUID = GUID::from_u128(0x557cf401_1a04_11d3_9a73_0000f81ef32e);
    /// 32 bits per pixel: blue, green, red, unused.
    const BGRX: i32 = 0x22009;

    fn check(status: Status) -> Result<()> {
        if status == Ok {
            Result::Ok(())
        } else {
            Err(format!("Picture could not be read or written (GDI+ {})", status.0).into())
        }
    }

    fn start() -> Result<()> {
        static STATUS: OnceLock<i32> = OnceLock::new();
        let status = STATUS.get_or_init(|| {
            let input = GdiplusStartupInput {
                GdiplusVersion: 1,
                ..Default::default()
            };
            let mut token = 0;
            // SAFETY: plain input; GDI+ stays loaded until the process ends.
            unsafe { GdiplusStartup(&raw mut token, &raw const input, std::ptr::null_mut()).0 }
        });
        check(Status(*status))
    }

    fn wide(path: &Path) -> Vec<u16> {
        path.as_os_str().encode_wide().chain([0]).collect()
    }

    struct Bitmap(*mut GpBitmap);
    impl Drop for Bitmap {
        fn drop(&mut self) {
            // SAFETY: created by GDI+ and owned here.
            unsafe { GdipDisposeImage(self.0.cast()) };
        }
    }

    struct Image(*mut GpImage);
    impl Drop for Image {
        fn drop(&mut self) {
            // SAFETY: created by GDI+ and owned here.
            unsafe { GdipDisposeImage(self.0) };
        }
    }

    /// Writes a JPEG thumbnail no larger than `width` by `height` pixels.
    #[expect(
        clippy::multiple_unsafe_ops_per_block,
        reason = "one Win32 call sequence under one SAFETY argument"
    )]
    pub(crate) fn thumbnail_jpeg(
        source: &Path,
        dest: &Path,
        width: u32,
        height: u32,
        quality: u32,
    ) -> Result<()> {
        start()?;
        let mut bitmap = Bitmap(std::ptr::null_mut());
        let mut thumbnail = Image(std::ptr::null_mut());
        // SAFETY: the source is opened read-only; GDI+ owns the returned thumbnail.
        unsafe {
            let name = wide(source);
            check(GdipCreateBitmapFromFile(
                PCWSTR(name.as_ptr()),
                &raw mut bitmap.0,
            ))?;
            check(GdipGetImageThumbnail(
                bitmap.0.cast(),
                width,
                height,
                &raw mut thumbnail.0,
                0,
                std::ptr::null_mut(),
            ))?;
            let mut quality = quality;
            let params = EncoderParameters {
                Count: 1,
                Parameter: [EncoderParameter {
                    Guid: EncoderQuality,
                    NumberOfValues: 1,
                    Type: EncoderParameterValueTypeLong.0 as u32,
                    Value: std::ptr::from_mut(&mut quality).cast(),
                }],
            };
            let name = wide(dest);
            check(GdipSaveImageToFile(
                thumbnail.0,
                PCWSTR(name.as_ptr()),
                &JPEG,
                &raw const params,
            ))
        }
    }

    #[expect(
        clippy::multiple_unsafe_ops_per_block,
        reason = "one Win32 call sequence under one SAFETY argument"
    )]
    pub(crate) fn write(path: &Path, w: i32, h: i32, pixels: &[u8]) -> Result<()> {
        if pixels.len() != w as usize * h as usize * 4 {
            return Err("Picture size does not match its pixels".into());
        }
        start()?;
        let mut bitmap = Bitmap(std::ptr::null_mut());
        // SAFETY: the size was checked; pixels outlive the bitmap, which only reads them.
        unsafe {
            let data = Some(pixels.as_ptr());
            check(GdipCreateBitmapFromScan0(
                w,
                h,
                w * 4,
                BGRX,
                data,
                &raw mut bitmap.0,
            ))?;
            let name = wide(path);
            check(GdipSaveImageToFile(
                bitmap.0.cast(),
                PCWSTR(name.as_ptr()),
                &PNG,
                std::ptr::null(),
            ))
        }
    }

    /// Scales pixels already in memory to exactly `tw` by `th`, with GDI+'s own filter.
    /// The caller picks a size that keeps the source's aspect ratio; this does not check it.
    #[expect(
        clippy::multiple_unsafe_ops_per_block,
        reason = "one Win32 call sequence under one SAFETY argument"
    )]
    pub(crate) fn scale(pixels: &[u8], w: i32, h: i32, tw: i32, th: i32) -> Result<Vec<u8>> {
        if pixels.len() != w as usize * h as usize * 4 {
            return Err("Picture size does not match its pixels".into());
        }
        start()?;
        let mut bitmap = Bitmap(std::ptr::null_mut());
        let mut thumb = Image(std::ptr::null_mut());
        // SAFETY: pixels outlive the source bitmap; the thumbnail is locked into our own
        // buffer before it is disposed.
        unsafe {
            let data = Some(pixels.as_ptr());
            check(GdipCreateBitmapFromScan0(
                w,
                h,
                w * 4,
                BGRX,
                data,
                &raw mut bitmap.0,
            ))?;
            check(GdipGetImageThumbnail(
                bitmap.0.cast(),
                tw as u32,
                th as u32,
                &raw mut thumb.0,
                0,
                std::ptr::null_mut(),
            ))?;
            let area = Rect {
                X: 0,
                Y: 0,
                Width: tw,
                Height: th,
            };
            let mut out = vec![0; tw as usize * th as usize * 4];
            let mut data = BitmapData {
                Width: tw as u32,
                Height: th as u32,
                Stride: tw * 4,
                PixelFormat: BGRX,
                Scan0: out.as_mut_ptr().cast(),
                Reserved: 0,
            };
            let flags = (ImageLockModeRead.0 | ImageLockModeUserInputBuf.0) as u32;
            check(GdipBitmapLockBits(
                thumb.0.cast(),
                &raw const area,
                flags,
                BGRX,
                &raw mut data,
            ))?;
            check(GdipBitmapUnlockBits(thumb.0.cast(), &raw mut data))?;
            Result::Ok(out)
        }
    }

    #[expect(
        clippy::multiple_unsafe_ops_per_block,
        reason = "one Win32 call sequence under one SAFETY argument"
    )]
    pub(crate) fn read(path: &Path) -> Result<(i32, i32, Vec<u8>)> {
        start()?;
        let mut bitmap = Bitmap(std::ptr::null_mut());
        let (mut w, mut h) = (0, 0);
        // SAFETY: the locked rows are copied before unlocking; the stride is whole rows of 4 bytes.
        unsafe {
            let name = wide(path);
            check(GdipCreateBitmapFromFile(
                PCWSTR(name.as_ptr()),
                &raw mut bitmap.0,
            ))?;
            check(GdipGetImageWidth(bitmap.0.cast(), &raw mut w))?;
            check(GdipGetImageHeight(bitmap.0.cast(), &raw mut h))?;
            let (w, h) = (i32::try_from(w)?, i32::try_from(h)?);
            let area = Rect {
                X: 0,
                Y: 0,
                Width: w,
                Height: h,
            };
            let mut pixels = vec![0; w as usize * h as usize * 4];
            let mut data = BitmapData {
                Width: w as u32,
                Height: h as u32,
                Stride: w * 4,
                PixelFormat: BGRX,
                Scan0: pixels.as_mut_ptr().cast(),
                Reserved: 0,
            };
            // Read into our own buffer.
            let flags = (ImageLockModeRead.0 | ImageLockModeUserInputBuf.0) as u32;
            check(GdipBitmapLockBits(
                bitmap.0,
                &raw const area,
                flags,
                BGRX,
                &raw mut data,
            ))?;
            check(GdipBitmapUnlockBits(bitmap.0, &raw mut data))?;
            Result::Ok((w, h, pixels))
        }
    }
}
#[expect(
    clippy::multiple_unsafe_ops_per_block,
    reason = "one Win32 call sequence under one SAFETY argument"
)]
pub(crate) fn read_window<T>(
    hwnd: windows::Win32::Foundation::HWND,
    read: impl FnOnce(i32, i32, &[u8]) -> Result<T>,
) -> Result<T> {
    let mut rect = RECT::default();
    // SAFETY: window is borrowed for this call and rect is writable.
    unsafe {
        if IsIconic(hwnd).as_bool() {
            return Err("Restore the client window before taking a screenshot".into());
        }
        GetClientRect(hwnd, &raw mut rect)?;
    }
    let (w, h) = (rect.right, rect.bottom);
    if !(1..=8192).contains(&w) || !(1..=8192).contains(&h) {
        return Err("Invalid window size".into());
    }
    let size = (w * h * 4) as u32;
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: 40,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            biSizeImage: size,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bits = std::ptr::null_mut();
    // SAFETY: top-down 32bpp DIB has exactly size bytes. Copy before releasing either GDI object.
    unsafe {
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
        // A newly created window can have a black compositor surface before its first paint.
        let mut result = Err("Windows could not capture the client".into());
        for flags in [PRINT_WINDOW_FLAGS(3), PRINT_WINDOW_FLAGS(1)] {
            if old.is_invalid() || !PrintWindow(hwnd, dc, flags).as_bool() || !GdiFlush().as_bool()
            {
                continue;
            }
            let bytes = std::slice::from_raw_parts(bits.cast::<u8>(), size as usize);
            if bytes.as_chunks::<4>().0.iter().any(|p| p[..3] != [0; 3]) {
                result = read(w, h, bytes);
                break;
            }
            result = Err(std::io::Error::new(
                std::io::ErrorKind::WouldBlock,
                "No image yet. Wait for the game to finish loading.",
            )
            .into());
        }
        let _ = SelectObject(dc, old);
        let _ = DeleteDC(dc);
        let _ = DeleteObject(bitmap.into());
        result
    }
}

pub(crate) fn preview(slot: Slot) -> Result<Frame> {
    client::window(slot, |hwnd, _, _| read_window(hwnd, thumbnail))
}

/// Feeds one client's live picture until its window changes or closes.
/// Each client has its own thread: Windows hands over a picture only when the game draws one.
pub(crate) fn stream(slot: Slot, every: &AtomicU64, show: &impl Fn(Frame)) -> Result<()> {
    client::window(slot, |hwnd, _, _| {
        // Looked up again now and then, because the game replaces its loading window.
        let end = Instant::now() + Duration::from_secs(3);
        while Instant::now() < end {
            show(read_window(hwnd, thumbnail)?);
            // Everyone waits for the same moments, so the window is drawn once for all clients.
            let every = every.load(Relaxed);
            std::thread::sleep(Duration::from_millis(every - now_ms() % every));
        }
        Ok(())
    })
}
#[expect(
    clippy::unnecessary_wraps,
    reason = "the reader `read_window` takes returns a Result"
)]
pub(crate) fn thumbnail(w: i32, h: i32, bytes: &[u8]) -> Result<Frame> {
    let step = (w.max(h) as usize).div_ceil(640);
    let width = (w as usize).div_ceil(step);
    let height = (h as usize).div_ceil(step);
    let mut rgba = Vec::with_capacity(width * height * 4);
    for line in bytes.chunks_exact(w as usize * 4).step_by(step) {
        for &[b, g, r, _] in line.as_chunks::<4>().0.iter().step_by(step) {
            rgba.extend_from_slice(&[r, g, b, 255]);
        }
    }
    Ok(Frame {
        width: width as u32,
        height: height as u32,
        bytes: rgba,
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use windows::Win32::Graphics::Gdi::UpdateWindow;
    use windows::{Win32::UI::WindowsAndMessaging::*, core::w};

    #[test]
    #[ignore = "Measures the running clients for five seconds"]
    #[expect(
        clippy::cast_precision_loss,
        reason = "counts and times shown to a person; far below 2^23"
    )]
    fn live_view_speed() {
        let every = AtomicU64::new(50);
        std::thread::scope(|threads| {
            for slot in client::SLOTS {
                let every = &every;
                threads.spawn(move || {
                    let frames = AtomicU64::new(0);
                    let start = Instant::now();
                    while start.elapsed() < Duration::from_secs(5) {
                        let show = |_| {
                            frames.fetch_add(1, Relaxed);
                        };
                        if let Err(e) = stream(slot, every, &show) {
                            return println!("{slot}: {e}");
                        }
                    }
                    let fps = frames.load(Relaxed) as f64 / start.elapsed().as_secs_f64();
                    println!("{slot}: {fps:.1} fps");
                });
            }
        });
    }
    #[test]
    #[expect(clippy::panic_in_result_fn, reason = "a failed assertion is the test")]
    fn only_retries_pending_frames() -> Result<()> {
        let mut calls = 0;
        let value = first_frame(|| {
            calls += 1;
            if calls == 1 {
                return Err(std::io::Error::from(std::io::ErrorKind::WouldBlock).into());
            }
            Ok(calls)
        })?;
        assert_eq!(value, 2);
        let failure = first_frame::<()>(|| {
            calls += 1;
            Err("Expired".into())
        });
        assert!(failure.is_err());
        assert_eq!(calls, 3);
        Ok(())
    }

    #[test]
    #[expect(clippy::panic_in_result_fn, reason = "a failed assertion is the test")]
    fn a_saved_picture_reads_back_the_same() -> Result<()> {
        let path = std::env::temp_dir().join(format!("efm-{}.png", std::process::id()));
        let raw = [12, 13, 14, 255].repeat(120 * 2);
        image::write(&path, 120, 2, &raw)?;
        let read = image::read(&path);
        let frame = load(&path);
        std::fs::remove_file(&path)?;
        let (w, h, pixels) = read?;
        assert_eq!((w, h), (120, 2));
        assert_eq!(pixels[..3], raw[..3]);
        assert_eq!(frame?.bytes[..4], [14, 13, 12, 255]);
        Ok(())
    }
    #[test]
    #[expect(clippy::panic_in_result_fn, reason = "a failed assertion is the test")]
    fn preview_preserves_edges_and_channels() -> Result<()> {
        let raw = [10, 20, 30, 0].repeat(1601 * 3);
        let frame = thumbnail(1601, 3, &raw)?;
        assert_eq!((frame.width, frame.height), (534, 1));
        assert_eq!(frame.bytes.len(), 534 * 4);
        assert_eq!(&frame.bytes[..4], &[30, 20, 10, 255]);
        Ok(())
    }

    #[test]
    #[expect(clippy::panic_in_result_fn, reason = "a failed assertion is the test")]
    #[expect(
        clippy::multiple_unsafe_ops_per_block,
        reason = "one Win32 call sequence under one SAFETY argument"
    )]
    pub(crate) fn capture_offscreen_test_window() -> Result<()> {
        // SAFETY: the built-in BUTTON class owns no external data. Destroy on the creating thread.
        unsafe {
            let hwnd = CreateWindowExW(
                WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
                w!("BUTTON"),
                w!("Preview test"),
                WS_POPUP | WS_VISIBLE,
                -30000,
                0,
                320,
                180,
                None,
                None,
                None,
                None,
            )?;
            let _ = UpdateWindow(hwnd);
            // Wait for composition of the first frame, even when the test runs before DWM's next refresh.
            let _ = windows::Win32::Graphics::Dwm::DwmFlush();
            let result = read_window(hwnd, thumbnail);
            DestroyWindow(hwnd)?;
            let frame = result?;
            assert_eq!((frame.width, frame.height), (320, 180));
            assert_eq!(frame.bytes[3], 255);
            assert!(
                frame
                    .bytes
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .any(|pixel| pixel[..3] != [0; 3])
            );
        }
        Ok(())
    }
}
