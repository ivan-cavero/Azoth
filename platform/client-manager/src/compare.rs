//! Builds a labelled side-by-side picture sheet from two clients' captures, so the owner
//! can judge synchronisation by eye instead of running an ad-hoc script.
use crate::{
    capture,
    client::Result,
    font::{self, Canvas, Rect},
};
use std::{
    path::{Path, PathBuf},
    thread,
};

/// Overall sheet width. Pictures never exceed this; a sheet that would run taller than
/// `MAX_H` splits into further pages instead of shrinking rows.
const SHEET_W: i32 = 1600;
const MAX_H: i32 = 2400;
const MARGIN: i32 = 16;
const GUTTER: i32 = 16;
const CELL_H: i32 = 440;
const BAR_H: i32 = 48;
const TITLE_H: i32 = 40;
const ROW_GAP: i32 = 20;
const TEXT_SCALE: i32 = 3;
const TITLE_SCALE: i32 = 3;
/// Captures over this far apart are drawn in the warning colour.
const WARNING_MS: i64 = 250;

const BG: [u8; 3] = [250, 250, 250];
const LETTERBOX: [u8; 3] = [24, 24, 24];
const BORDER: [u8; 3] = [190, 190, 190];
const BAR_NORMAL: [u8; 3] = [232, 232, 232];
const BAR_WARNING: [u8; 3] = [255, 214, 186];
const TEXT_NORMAL: [u8; 3] = [40, 40, 40];
const TEXT_WARNING: [u8; 3] = [190, 40, 20];

/// A rectangle to cut out of a picture before it is scaled, in that picture's own pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Crop {
    x: u32,
    y: u32,
    w: u32,
    h: u32,
}

impl Crop {
    pub(crate) fn parse(text: &str) -> Result<Self> {
        let parts: Vec<&str> = text.split(',').collect();
        let [x, y, w, h] = parts[..] else {
            return Err(format!("Expected a crop as X,Y,W,H, got {text}").into());
        };
        let crop = Self {
            x: x.trim()
                .parse()
                .map_err(|_| format!("Invalid crop X in {text}"))?,
            y: y.trim()
                .parse()
                .map_err(|_| format!("Invalid crop Y in {text}"))?,
            w: w.trim()
                .parse()
                .map_err(|_| format!("Invalid crop W in {text}"))?,
            h: h.trim()
                .parse()
                .map_err(|_| format!("Invalid crop H in {text}"))?,
        };
        if crop.w == 0 || crop.h == 0 {
            return Err(format!("Crop width and height must be at least 1, got {text}").into());
        }
        Ok(crop)
    }

    /// The same crop, once it is known to fit inside a picture of this size.
    fn fit_to(self, width: i32, height: i32) -> Result<Self> {
        let (width, height) = (u32::try_from(width)?, u32::try_from(height)?);
        if self.x.checked_add(self.w).is_none_or(|right| right > width)
            || self
                .y
                .checked_add(self.h)
                .is_none_or(|bottom| bottom > height)
        {
            return Err(format!(
                "Crop {},{},{},{} does not fit a {width}x{height} picture",
                self.x, self.y, self.w, self.h
            )
            .into());
        }
        Ok(self)
    }
}

/// One line of the sheet: a label and the two pictures it compares, each with its own
/// optional crop.
#[derive(Clone, Debug)]
pub(crate) struct Row {
    label: String,
    left: PathBuf,
    right: PathBuf,
    left_crop: Option<Crop>,
    right_crop: Option<Crop>,
}

impl Row {
    pub(crate) fn parse(text: &str) -> Result<Self> {
        let parts: Vec<&str> = text.split('|').collect();
        match parts[..] {
            [label, left, right] => Ok(Self {
                label: label.to_owned(),
                left: left.into(),
                right: right.into(),
                left_crop: None,
                right_crop: None,
            }),
            [label, left, right, left_crop, right_crop] => Ok(Self {
                label: label.to_owned(),
                left: left.into(),
                right: right.into(),
                left_crop: Some(Crop::parse(left_crop)?),
                right_crop: Some(Crop::parse(right_crop)?),
            }),
            _ => Err(format!(
                "Expected ROW as LABEL|LEFT|RIGHT or LABEL|LEFT|RIGHT|X,Y,W,H|X,Y,W,H, got {text}"
            )
            .into()),
        }
    }

    /// Applies the command's default crop to a side that named none of its own.
    fn with_default_crop(mut self, default: Option<Crop>) -> Self {
        self.left_crop = self.left_crop.or(default);
        self.right_crop = self.right_crop.or(default);
        self
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Options {
    pub left_title: String,
    pub right_title: String,
    pub crop: Option<Crop>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            left_title: "Owner's screen".to_owned(),
            right_title: "Seen by the other".to_owned(),
            crop: None,
        }
    }
}

struct Cell {
    w: i32,
    h: i32,
    pixels: Vec<u8>,
}

fn load_cell(path: &Path, crop: Option<Crop>) -> Result<Cell> {
    let (w, h, pixels) = capture::image::read(path)?;
    let Some(crop) = crop else {
        return Ok(Cell { w, h, pixels });
    };
    let crop = crop.fit_to(w, h)?;
    let stride = w as usize * 4;
    let mut cropped = Vec::with_capacity(crop.w as usize * crop.h as usize * 4);
    for row in crop.y..crop.y + crop.h {
        let start = row as usize * stride + crop.x as usize * 4;
        let end = start + crop.w as usize * 4;
        cropped.extend_from_slice(&pixels[start..end]);
    }
    Ok(Cell {
        w: i32::try_from(crop.w)?,
        h: i32::try_from(crop.h)?,
        pixels: cropped,
    })
}

/// The largest size with `src`'s own aspect ratio that still fits inside `box_w` by
/// `box_h`, so a picture is only ever scaled down or up evenly, never stretched.
pub(crate) fn fit_in_box(src_w: i32, src_h: i32, box_w: i32, box_h: i32) -> (i32, i32) {
    if src_w <= 0 || src_h <= 0 {
        return (0, 0);
    }
    let scale = (f64::from(box_w) / f64::from(src_w)).min(f64::from(box_h) / f64::from(src_h));
    let w = ((f64::from(src_w) * scale).round() as i32).clamp(1, box_w);
    let h = ((f64::from(src_h) * scale).round() as i32).clamp(1, box_h);
    (w, h)
}

fn blit(canvas: &mut Canvas<'_>, at: Rect, src: &[u8]) {
    for row in 0..at.h {
        for col in 0..at.w {
            let index = (row * at.w + col) as usize * 4;
            let color = [src[index + 2], src[index + 1], src[index]];
            canvas.set_pixel(at.x + col, at.y + row, color);
        }
    }
}

fn draw_border(canvas: &mut Canvas<'_>, at: Rect) {
    for col in 0..at.w {
        canvas.set_pixel(at.x + col, at.y, BORDER);
        canvas.set_pixel(at.x + col, at.y + at.h - 1, BORDER);
    }
    for row in 0..at.h {
        canvas.set_pixel(at.x, at.y + row, BORDER);
        canvas.set_pixel(at.x + at.w - 1, at.y + row, BORDER);
    }
}

/// Draws one picture, letterboxed and centred, inside a box of fixed size so both sides
/// of a row come out the same size without either one being stretched.
fn draw_cell(canvas: &mut Canvas<'_>, at: Rect, cell: &Cell) -> Result<()> {
    canvas.fill_rect(at, LETTERBOX);
    let (w, h) = fit_in_box(cell.w, cell.h, at.w, at.h);
    if w > 0 && h > 0 {
        let scaled = capture::image::scale(&cell.pixels, cell.w, cell.h, w, h)?;
        let (ox, oy) = (at.x + (at.w - w) / 2, at.y + (at.h - h) / 2);
        blit(canvas, Rect { x: ox, y: oy, w, h }, &scaled);
    }
    draw_border(canvas, at);
    Ok(())
}

fn draw_centered(canvas: &mut Canvas<'_>, at: Rect, text: &str, scale: i32, color: [u8; 3]) {
    let text_w = font::text_width(text, scale);
    let text_h = font::GLYPH_H * scale;
    canvas.draw_text(
        at.x + (at.w - text_w).max(0) / 2,
        at.y + (at.h - text_h).max(0) / 2,
        text,
        scale,
        color,
    );
}

/// The time a capture was taken, in Unix milliseconds, when its file name is that number
/// (as `efm capture` names them). `None` for a picture named anything else.
fn capture_time_ms(path: &Path) -> Option<i64> {
    path.file_stem()?.to_str()?.parse().ok()
}

fn draw_bar(canvas: &mut Canvas<'_>, y: i32, bar_w: i32, row: &Row) {
    let (left_ms, right_ms) = (capture_time_ms(&row.left), capture_time_ms(&row.right));
    let diff = left_ms.zip(right_ms).map(|(l, r)| (l - r).abs());
    let warn = diff.is_some_and(|d| d > WARNING_MS);
    let (bg, fg) = if warn {
        (BAR_WARNING, TEXT_WARNING)
    } else {
        (BAR_NORMAL, TEXT_NORMAL)
    };
    canvas.fill_rect(
        Rect {
            x: MARGIN,
            y,
            w: bar_w,
            h: BAR_H,
        },
        bg,
    );
    let text_y = y + (BAR_H - font::GLYPH_H * TEXT_SCALE) / 2;
    canvas.draw_text(MARGIN + 8, text_y, &row.label, TEXT_SCALE, fg);
    let times = match (left_ms, right_ms, diff) {
        (Some(l), Some(r), Some(d)) => format!("L {l} R {r} DIFF {d}MS"),
        (Some(l), Some(r), None) => format!("L {l} R {r}"),
        (Some(l), None, _) => format!("L {l} R -"),
        (None, Some(r), _) => format!("L - R {r}"),
        (None, None, _) => "L - R -".to_owned(),
    };
    let times_w = font::text_width(&times, TEXT_SCALE);
    canvas.draw_text(MARGIN + bar_w - 8 - times_w, text_y, &times, TEXT_SCALE, fg);
}

/// How many rows fit on one page without passing `MAX_H`, and the pages that result.
fn paginate(rows: &[Row]) -> Vec<&[Row]> {
    let budget = MAX_H - 2 * MARGIN - TITLE_H;
    let row_h = BAR_H + CELL_H + ROW_GAP;
    let per_page = usize::try_from(budget / row_h).unwrap_or(0).max(1);
    rows.chunks(per_page).collect()
}

fn cell_width() -> i32 {
    (SHEET_W - 2 * MARGIN - GUTTER) / 2
}

fn render_page(options: &Options, rows: &[Row]) -> Result<(i32, i32, Vec<u8>)> {
    let cell_w = cell_width();
    let row_h = BAR_H + CELL_H + ROW_GAP;
    let height = 2 * MARGIN + TITLE_H + ROW_GAP + i32::try_from(rows.len())? * row_h;
    let mut pixels = vec![0u8; (SHEET_W * height * 4) as usize];
    let right_x = MARGIN + cell_w + GUTTER;
    {
        let mut canvas = Canvas::new(&mut pixels, SHEET_W, height);
        canvas.fill_rect(
            Rect {
                x: 0,
                y: 0,
                w: SHEET_W,
                h: height,
            },
            BG,
        );
        let title = Rect {
            x: MARGIN,
            y: MARGIN,
            w: cell_w,
            h: TITLE_H,
        };
        canvas.fill_rect(title, BAR_NORMAL);
        canvas.fill_rect(
            Rect {
                x: right_x,
                ..title
            },
            BAR_NORMAL,
        );
        draw_centered(
            &mut canvas,
            title,
            &options.left_title,
            TITLE_SCALE,
            TEXT_NORMAL,
        );
        draw_centered(
            &mut canvas,
            Rect {
                x: right_x,
                ..title
            },
            &options.right_title,
            TITLE_SCALE,
            TEXT_NORMAL,
        );

        let mut y = MARGIN + TITLE_H + ROW_GAP;
        for row in rows {
            draw_bar(&mut canvas, y, 2 * cell_w + GUTTER, row);
            let cy = y + BAR_H;
            let left_cell = load_cell(&row.left, row.left_crop)?;
            let right_cell = load_cell(&row.right, row.right_crop)?;
            let cell_box = Rect {
                x: MARGIN,
                y: cy,
                w: cell_w,
                h: CELL_H,
            };
            draw_cell(&mut canvas, cell_box, &left_cell)?;
            draw_cell(
                &mut canvas,
                Rect {
                    x: right_x,
                    ..cell_box
                },
                &right_cell,
            )?;
            y += row_h;
        }
    }
    Ok((SHEET_W, height, pixels))
}

fn page_path(out: &Path, page: usize) -> PathBuf {
    if page == 1 {
        return out.to_owned();
    }
    let stem = out.file_stem().and_then(|s| s.to_str()).unwrap_or("out");
    let ext = out.extension().and_then(|s| s.to_str()).unwrap_or("png");
    out.with_file_name(format!("{stem}-{page}.{ext}"))
}

/// Writes one or more labelled side-by-side sheets to `out` (and `OUT-2.png`, and so on
/// when the rows do not fit on one page).
pub(crate) fn compare(out: &Path, options: &Options, rows: &[Row]) -> Result<Vec<PathBuf>> {
    if rows.is_empty() {
        return Err("At least one ROW is required".into());
    }
    let rows: Vec<Row> = rows
        .iter()
        .cloned()
        .map(|row| row.with_default_crop(options.crop))
        .collect();
    let mut written = Vec::new();
    for (index, page_rows) in paginate(&rows).into_iter().enumerate() {
        let (w, h, pixels) = render_page(options, page_rows)?;
        let path = page_path(out, index + 1);
        capture::image::write(&path, w, h, &pixels)?;
        written.push(path);
    }
    Ok(written)
}

/// Captures clients A and B as close to the same moment as `efm capture` allows, and
/// writes a one-row sheet of the result. Uses the same reservations as `capture`: none.
pub(crate) fn compare_now(out: &Path, label: &str) -> Result<Vec<PathBuf>> {
    let a: crate::client::Slot = "A".parse()?;
    let b: crate::client::Slot = "B".parse()?;
    let (left, right) = thread::scope(|scope| {
        let left = scope.spawn(|| capture::capture(a).map_err(|e| e.to_string()));
        let right = scope.spawn(|| capture::capture(b).map_err(|e| e.to_string()));
        (left.join(), right.join())
    });
    let left = left
        .map_err(|_| "Capturing client A panicked")?
        .map_err(|e| format!("Client A: {e}"))?;
    let right = right
        .map_err(|_| "Capturing client B panicked")?
        .map_err(|e| format!("Client B: {e}"))?;
    let row = Row {
        label: label.to_owned(),
        left: left.into(),
        right: right.into(),
        left_crop: None,
        right_crop: None,
    };
    compare(out, &Options::default(), std::slice::from_ref(&row))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn a_row_parses_with_and_without_its_own_crops() {
        let row = Row::parse("Jump|a.png|b.png").expect("plain row");
        assert_eq!(row.label, "Jump");
        assert_eq!(row.left, PathBuf::from("a.png"));
        assert_eq!(row.right, PathBuf::from("b.png"));
        assert_eq!(row.left_crop, None);

        let row = Row::parse("Jump|a.png|b.png|10,20,30,40|1,2,3,4").expect("cropped row");
        assert_eq!(
            row.left_crop,
            Some(Crop {
                x: 10,
                y: 20,
                w: 30,
                h: 40
            })
        );
        assert_eq!(
            row.right_crop,
            Some(Crop {
                x: 1,
                y: 2,
                w: 3,
                h: 4
            })
        );

        assert!(Row::parse("Jump|a.png").is_err());
        assert!(Row::parse("Jump|a.png|b.png|1,2,3,4").is_err());
    }

    #[test]
    fn a_rows_own_crop_wins_over_the_default() {
        let default = Some(Crop {
            x: 0,
            y: 0,
            w: 5,
            h: 5,
        });
        let with_own = Row::parse("A|a.png|b.png|1,1,2,2|3,3,4,4")
            .expect("row")
            .with_default_crop(default);
        assert_eq!(
            with_own.left_crop,
            Some(Crop {
                x: 1,
                y: 1,
                w: 2,
                h: 2
            })
        );
        let without_own = Row::parse("A|a.png|b.png")
            .expect("row")
            .with_default_crop(default);
        assert_eq!(without_own.left_crop, default);
        assert_eq!(without_own.right_crop, default);
    }

    #[test]
    fn a_crop_must_fit_inside_its_picture() {
        let crop = Crop::parse("10,10,100,100").expect("valid shape");
        assert_eq!(
            crop,
            Crop {
                x: 10,
                y: 10,
                w: 100,
                h: 100
            }
        );
        assert!(crop.fit_to(200, 200).is_ok());
        assert!(crop.fit_to(50, 200).is_err());
        assert!(crop.fit_to(200, 50).is_err());
        assert!(Crop::parse("0,0,0,10").is_err());
        assert!(Crop::parse("1,2,3").is_err());
        assert!(Crop::parse("1,2,x,4").is_err());
    }

    #[test]
    fn fitting_a_box_keeps_the_aspect_ratio_and_never_upscales_past_the_box() {
        assert_eq!(fit_in_box(1920, 1080, 776, 440), (776, 437));
        assert_eq!(fit_in_box(1080, 1920, 776, 440), (248, 440));
        assert_eq!(fit_in_box(100, 100, 776, 440), (440, 440));
        assert_eq!(fit_in_box(0, 100, 776, 440), (0, 0));
    }

    #[test]
    fn pages_split_once_rows_would_pass_the_height_cap() {
        let row = || Row::parse("R|a.png|b.png").expect("row");
        let four: Vec<Row> = (0..4).map(|_| row()).collect();
        assert_eq!(paginate(&four).len(), 1);
        let five: Vec<Row> = (0..5).map(|_| row()).collect();
        let pages = paginate(&five);
        assert_eq!(pages.len(), 2);
        assert_eq!(pages[0].len() + pages[1].len(), 5);
        assert!(pages.iter().all(|p| !p.is_empty()));
    }

    #[test]
    fn page_paths_number_from_the_second_page() {
        let out = Path::new("run/sheet.png");
        assert_eq!(page_path(out, 1), out);
        assert_eq!(page_path(out, 2), Path::new("run/sheet-2.png"));
        assert_eq!(page_path(out, 3), Path::new("run/sheet-3.png"));
    }

    #[test]
    #[expect(clippy::panic_in_result_fn, reason = "a failed assertion is the test")]
    fn a_two_row_sheet_renders_without_a_crop() -> Result<()> {
        let dir = std::env::temp_dir().join(format!("efm-compare-{}", std::process::id()));
        fs::create_dir_all(&dir)?;
        let left = dir.join("1000.png");
        let right = dir.join("1400.png");
        capture::image::write(&left, 200, 100, &[10, 20, 30, 0].repeat(200 * 100))?;
        capture::image::write(&right, 100, 200, &[30, 20, 10, 0].repeat(100 * 200))?;
        let out = dir.join("sheet.png");
        let rows = vec![
            Row::parse(&format!("Jump|{}|{}", left.display(), right.display()))?,
            Row::parse(&format!("Block|{}|{}", left.display(), right.display()))?,
        ];
        let result = compare(&out, &Options::default(), &rows);
        let read_back = result
            .as_ref()
            .ok()
            .map(|paths| capture::image::read(&paths[0]));
        let _ = fs::remove_dir_all(&dir);
        let paths = result?;
        assert_eq!(paths, vec![out]);
        let (w, h, _) = read_back.expect("rendered")?;
        assert_eq!(w, SHEET_W);
        assert!(h > 0);
        Ok(())
    }
}
