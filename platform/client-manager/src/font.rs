//! A tiny embedded 5x7 bitmap font for drawing labels and times onto a picture sheet.
//! Uppercase ASCII only: accented letters are folded to their base letter and anything
//! else this font cannot draw becomes a space.
use std::{collections::HashMap, sync::OnceLock};

pub(crate) const GLYPH_W: i32 = 5;
pub(crate) const GLYPH_H: i32 = 7;

/// One block per glyph: a token line (the character, or the word SPACE), then 7 rows of
/// 5 columns where '#' is a lit pixel. Blocks are separated by a blank line.
const ART: &str = r"
SPACE
.....
.....
.....
.....
.....
.....
.....

0
.###.
#...#
#..##
#.#.#
##..#
#...#
.###.

1
..#..
.##..
..#..
..#..
..#..
..#..
.###.

2
.###.
#...#
....#
...#.
..#..
.#...
#####

3
.###.
#...#
....#
..##.
....#
#...#
.###.

4
...#.
..##.
.#.#.
#..#.
#####
...#.
...#.

5
#####
#....
####.
....#
....#
#...#
.###.

6
.###.
#....
#....
####.
#...#
#...#
.###.

7
#####
....#
...#.
..#..
.#...
.#...
.#...

8
.###.
#...#
#...#
.###.
#...#
#...#
.###.

9
.###.
#...#
#...#
.####
....#
...#.
.###.

A
.###.
#...#
#...#
#####
#...#
#...#
#...#

B
####.
#...#
#...#
####.
#...#
#...#
####.

C
.####
#....
#....
#....
#....
#....
.####

D
####.
#...#
#...#
#...#
#...#
#...#
####.

E
#####
#....
#....
####.
#....
#....
#####

F
#####
#....
#....
####.
#....
#....
#....

G
.####
#....
#....
#.###
#...#
#...#
.####

H
#...#
#...#
#...#
#####
#...#
#...#
#...#

I
.###.
..#..
..#..
..#..
..#..
..#..
.###.

J
...##
....#
....#
....#
....#
#...#
.###.

K
#...#
#..#.
#.#..
##...
#.#..
#..#.
#...#

L
#....
#....
#....
#....
#....
#....
#####

M
#...#
##.##
#.#.#
#...#
#...#
#...#
#...#

N
#...#
##..#
#.#.#
#..##
#...#
#...#
#...#

O
.###.
#...#
#...#
#...#
#...#
#...#
.###.

P
####.
#...#
#...#
####.
#....
#....
#....

Q
.###.
#...#
#...#
#...#
#.#.#
#..#.
.##.#

R
####.
#...#
#...#
####.
#.#..
#..#.
#...#

S
.####
#....
#....
.###.
....#
....#
####.

T
#####
..#..
..#..
..#..
..#..
..#..
..#..

U
#...#
#...#
#...#
#...#
#...#
#...#
.###.

V
#...#
#...#
#...#
#...#
#...#
.#.#.
..#..

W
#...#
#...#
#...#
#.#.#
#.#.#
##.##
#...#

X
#...#
#...#
.#.#.
..#..
.#.#.
#...#
#...#

Y
#...#
#...#
.#.#.
..#..
..#..
..#..
..#..

Z
#####
....#
...#.
..#..
.#...
#....
#####

+
.....
..#..
..#..
#####
..#..
..#..
.....

-
.....
.....
.....
#####
.....
.....
.....

=
.....
.....
#####
.....
#####
.....
.....

:
.....
..#..
..#..
.....
..#..
..#..
.....

.
.....
.....
.....
.....
.....
..#..
..#..

,
.....
.....
.....
.....
..#..
..#..
.#...

(
...#.
..#..
.#...
.#...
.#...
..#..
...#.

)
.#...
..#..
...#.
...#.
...#.
..#..
.#...

/
....#
...#.
...#.
..#..
.#...
.#...
#....

'
..#..
..#..
.#...
.....
.....
.....
.....
";

fn build_font() -> HashMap<char, [u8; 7]> {
    let mut map = HashMap::new();
    for block in ART.split("\n\n") {
        let mut lines = block.trim().lines();
        let Some(token) = lines.next().map(str::trim) else {
            continue;
        };
        if token.is_empty() {
            continue;
        }
        let ch = if token == "SPACE" {
            ' '
        } else {
            token.chars().next().expect("non-empty token")
        };
        let mut rows = [0u8; 7];
        for (row, line) in lines.enumerate().take(7) {
            let mut bits = 0u8;
            for (col, pixel) in line.trim_end().chars().enumerate().take(GLYPH_W as usize) {
                if pixel == '#' {
                    bits |= 1 << (GLYPH_W as usize - 1 - col);
                }
            }
            rows[row] = bits;
        }
        map.insert(ch, rows);
    }
    map
}

fn font() -> &'static HashMap<char, [u8; 7]> {
    static FONT: OnceLock<HashMap<char, [u8; 7]>> = OnceLock::new();
    FONT.get_or_init(build_font)
}

fn strip_accent(ch: char) -> char {
    match ch {
        'á' | 'à' | 'ä' | 'â' | 'Á' | 'À' | 'Ä' | 'Â' => 'a',
        'é' | 'è' | 'ë' | 'ê' | 'É' | 'È' | 'Ë' | 'Ê' => 'e',
        'í' | 'ì' | 'ï' | 'î' | 'Í' | 'Ì' | 'Ï' | 'Î' => 'i',
        'ó' | 'ò' | 'ö' | 'ô' | 'Ó' | 'Ò' | 'Ö' | 'Ô' => 'o',
        'ú' | 'ù' | 'ü' | 'û' | 'Ú' | 'Ù' | 'Ü' | 'Û' => 'u',
        'ñ' | 'Ñ' => 'n',
        'ç' | 'Ç' => 'c',
        other => other,
    }
}

/// Uppercases ASCII, folds known accented Latin letters to their base letter, and turns
/// anything this font cannot draw into a space.
pub(crate) fn normalize(text: &str) -> String {
    text.chars()
        .map(strip_accent)
        .map(|ch| ch.to_ascii_uppercase())
        .map(|ch| if font().contains_key(&ch) { ch } else { ' ' })
        .collect()
}

/// The width in pixels of `text` drawn with `Canvas::draw_text` at this scale.
#[expect(
    clippy::cast_possible_wrap,
    reason = "a label or title is a short line, far below i32::MAX characters"
)]
pub(crate) fn text_width(text: &str, scale: i32) -> i32 {
    let glyphs = normalize(text).chars().count() as i32;
    if glyphs == 0 {
        0
    } else {
        glyphs * (GLYPH_W + 1) * scale - scale
    }
}

/// A rectangle in a `Canvas`'s own pixels.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

/// A BGRX picture buffer this module draws rectangles and text onto.
pub(crate) struct Canvas<'a> {
    pixels: &'a mut [u8],
    width: i32,
    height: i32,
}

impl<'a> Canvas<'a> {
    pub(crate) fn new(pixels: &'a mut [u8], width: i32, height: i32) -> Self {
        Self {
            pixels,
            width,
            height,
        }
    }

    /// Writes one BGRX pixel, silently clipped to the canvas.
    pub(crate) fn set_pixel(&mut self, x: i32, y: i32, color: [u8; 3]) {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return;
        }
        let at = ((y * self.width + x) * 4) as usize;
        self.pixels[at] = color[2];
        self.pixels[at + 1] = color[1];
        self.pixels[at + 2] = color[0];
        self.pixels[at + 3] = 255;
    }

    pub(crate) fn fill_rect(&mut self, at: Rect, color: [u8; 3]) {
        for row in at.y..at.y + at.h {
            for col in at.x..at.x + at.w {
                self.set_pixel(col, row, color);
            }
        }
    }

    /// Draws `text` left to right, one glyph cell (plus one column of spacing) at a time.
    pub(crate) fn draw_text(&mut self, x: i32, y: i32, text: &str, scale: i32, color: [u8; 3]) {
        let mut cursor = x;
        for ch in normalize(text).chars() {
            if let Some(bits) = font().get(&ch) {
                self.draw_glyph(cursor, y, *bits, scale, color);
            }
            cursor += (GLYPH_W + 1) * scale;
        }
    }

    #[expect(
        clippy::cast_possible_wrap,
        reason = "a glyph has 7 rows, far below i32::MAX"
    )]
    fn draw_glyph(&mut self, x: i32, y: i32, bits: [u8; 7], scale: i32, color: [u8; 3]) {
        for (row, mask) in bits.into_iter().enumerate() {
            for col in 0..GLYPH_W {
                if mask & (1 << (GLYPH_W - 1 - col)) == 0 {
                    continue;
                }
                let (px0, py0) = (x + col * scale, y + row as i32 * scale);
                for dy in 0..scale {
                    for dx in 0..scale {
                        self.set_pixel(px0 + dx, py0 + dy, color);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_drawable_character_has_a_glyph() {
        let chars = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ+-=:.,()/'";
        for ch in chars.chars() {
            assert!(font().contains_key(&ch), "missing glyph for {ch}");
        }
        assert!(font().contains_key(&' '), "missing space glyph");
    }

    #[test]
    fn accents_fold_to_their_base_letter_and_unknowns_become_space() {
        assert_eq!(normalize("Café niño"), "CAFE NINO");
        assert_eq!(normalize("50%"), "50 ");
    }

    #[test]
    fn text_width_grows_by_one_cell_per_character() {
        assert_eq!(text_width("", 2), 0);
        assert_eq!(text_width("A", 2), (GLYPH_W + 1) * 2 - 2);
        assert_eq!(text_width("AB", 2) - text_width("A", 2), (GLYPH_W + 1) * 2);
    }

    #[test]
    fn a_filled_rectangle_stays_inside_the_canvas() {
        let (w, h) = (6, 4);
        let mut pixels = vec![0u8; (w * h * 4) as usize];
        let mut canvas = Canvas::new(&mut pixels, w, h);
        canvas.fill_rect(
            Rect {
                x: -1,
                y: -1,
                w: 10,
                h: 10,
            },
            [255, 0, 0],
        );
        for px in pixels.as_chunks::<4>().0 {
            assert_eq!(*px, [0, 0, 255, 255]);
        }
    }
}
