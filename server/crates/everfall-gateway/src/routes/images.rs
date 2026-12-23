//! Content-service images mock (Azoth-local placeholder).
//!
//! Observed (2026-09-11 session, discovery dumps 0012-0026): the client fetches
//! .dds images from client.content-service.amazongames.com:
//! * nw_maintenance__modal_ct-*.dds / nw_maintenance_tile*.dds (maintenance modal)
//! * newstile2.dds (news tiles)
//!
//! A 404 makes the client retry 5x and show blank/white art (observed live).
//! This serves a valid 256x256 uncompressed BGRA DDS placeholder (dark navy,
//! built once) so the UI renders something and stops retrying. Real art can
//! replace the placeholder file later.
//!
//! Override: <discovery_dir>/placeholder.dds served verbatim.

use std::path::Path;
use std::sync::OnceLock;

use crate::routes::override_bytes;

pub(crate) const OVERRIDE_NAME: &str = "placeholder.dds";
const WIDTH: u32 = 256;
const HEIGHT: u32 = 256;

fn build_dds() -> Vec<u8> {
    // DDS_HEADER: magic, size 124, CAPS|HEIGHT|WIDTH|PITCH|PIXELFORMAT, dims, pitch,
    // 11 reserved, DDS_PIXELFORMAT (RGB 32bpp BGRA masks), DDSCAPS_TEXTURE.
    // Total header slot is 128 bytes: 4 magic + 124 struct + 4 unused.
    let mut header = Vec::with_capacity(128);
    header.extend_from_slice(b"DDS ");
    let ints: [u32; 7] = [124, 0x0000_100f, HEIGHT, WIDTH, WIDTH * 4, 0, 0];
    for value in ints {
        header.extend_from_slice(&value.to_le_bytes());
    }
    for _ in 0..11 {
        header.extend_from_slice(&0u32.to_le_bytes());
    }
    let pixel_format: [u32; 8] = [
        32,
        0x40,
        0,
        32,
        0x00ff_0000,
        0x0000_ff00,
        0x0000_00ff,
        0xff00_0000,
    ];
    for value in pixel_format {
        header.extend_from_slice(&value.to_le_bytes());
    }
    let caps: [u32; 4] = [0x1000, 0, 0, 0];
    for value in caps {
        header.extend_from_slice(&value.to_le_bytes());
    }
    header.extend_from_slice(&[0u8; 4]);
    let pixel_count =
        usize::try_from(WIDTH).unwrap_or(256) * usize::try_from(HEIGHT).unwrap_or(256);
    header.reserve(pixel_count * 4);
    for _ in 0..pixel_count {
        // BGRA dark navy.
        header.extend_from_slice(&[0x30, 0x10, 0x08, 0xff]);
    }
    header
}

fn placeholder() -> &'static [u8] {
    static DDS: OnceLock<Vec<u8>> = OnceLock::new();
    DDS.get_or_init(build_dds)
}

pub(crate) fn images_response(discovery_dir: &Path) -> Vec<u8> {
    if let Some(bytes) = override_bytes(discovery_dir, OVERRIDE_NAME) {
        return bytes;
    }
    placeholder().to_vec()
}

pub(crate) fn is_images_path(path: &str) -> bool {
    path.split_once('?')
        .map_or(path, |(before, _)| before)
        .contains("/images/")
}
