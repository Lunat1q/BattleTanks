//! Block-built text (the title logo, screen headings): every glyph pixel is one 8-unit terrain cell of brick, steel,
//! water, ice, trees or gold, painted with the field's own patterns; and the pixel-art frame of the player cards.

use super::art_world::{brick_at, gold_at, ice_at, steel_at, trees_at, water_at};
use super::canvas::*;
use super::font::{Glyph, letter};
use bevy::image::ImageSampler;
use bevy::math::Vec2;
use bevy::prelude::Image;

/// One glyph pixel is one 8-unit terrain cell: a steel plate, or two bricks by four courses.
const CELL: f32 = 8.0;
/// Drop shadow offset, units.
const SHADOW: f32 = 3.0;

/// What a block word is built from.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Block {
    Brick,
    Steel,
    Water,
    Ice,
    Trees,
    Gold,
}

impl Block {
    /// The material's colour, for headings drawn as plain text.
    pub fn color(self) -> bevy::color::Color {
        use bevy::color::Color;
        match self {
            Block::Brick => Color::srgb(0.86, 0.42, 0.28),
            Block::Steel => Color::srgb(0.78, 0.82, 0.90),
            Block::Water => Color::srgb(0.40, 0.66, 1.0),
            Block::Ice => Color::srgb(0.72, 0.92, 1.0),
            Block::Trees => Color::srgb(0.45, 0.85, 0.38),
            Block::Gold => Color::srgb(1.0, 0.80, 0.32),
        }
    }

    fn at(self, q: Vec2) -> C {
        match self {
            Block::Brick => brick_at(q),
            Block::Steel => steel_at(q),
            // Water and trees are dark field textures, lifted so letters of them read on a black screen.
            Block::Water => shade(water_at(q, 0.0), 1.7),
            Block::Ice => ice_at(q),
            Block::Trees => shade(trees_at(q), 1.5),
            Block::Gold => gold_at(q),
        }
    }
}

/// Glyph cells of `words` (a space between them), row-major from the top-left: `(columns, rows, cells)`. A letter
/// takes 5 columns plus one apart, a space 2 more, so words sit 3 columns apart. 7 rows, plus 3 on top when a letter
/// carries a mark above (2 for the mark, 1 apart) and 2 under for a mark below.
fn cells(words: &[(&str, Block)]) -> (usize, usize, Vec<Option<Block>>) {
    let letters: Vec<(Option<Glyph>, Block)> = words
        .iter()
        .enumerate()
        .flat_map(|(i, &(word, m))| (if i > 0 { " " } else { "" }).chars().chain(word.chars()).map(move |ch| (letter(ch), m)))
        .collect();
    let top = if letters.iter().any(|(g, _)| g.as_ref().is_some_and(|g| g.above.is_some())) { 3 } else { 0 };
    let below = if letters.iter().any(|(g, _)| g.as_ref().is_some_and(|g| g.below.is_some())) { 2 } else { 0 };
    let mut lit = Vec::new();
    let mut x = 0;
    for (g, m) in letters {
        let Some(g) = g else {
            x += 2;
            continue;
        };
        let marks = g
            .above
            .iter()
            .flat_map(|a| a.iter().enumerate())
            .chain(g.below.iter().flat_map(|b| b.iter().enumerate().map(|(r, row)| (r + top + 7, row))));
        for (r, row) in g.rows.iter().enumerate().map(|(r, row)| (r + top, row)).chain(marks) {
            lit.extend(row.bytes().enumerate().filter(|&(_, b)| b == b'#').map(|(c, _)| (x + c, r, m)));
        }
        x += 6;
    }
    let cols = x.saturating_sub(1).max(1);
    let rows = top + 7 + below;
    let mut grid = vec![None; cols * rows];
    for (c, r, m) in lit {
        grid[r * cols + c] = Some(m);
    }
    (cols, rows, grid)
}

/// Size of `block_text(words, _)` in units.
pub fn block_size(words: &[(&str, Block)]) -> Vec2 {
    let (cols, rows, _) = cells(words);
    Vec2::new(cols as f32 * CELL + SHADOW, rows as f32 * CELL + SHADOW)
}

/// `words` built from their blocks at `k` px per unit, with a drop shadow, transparent around the letters.
pub fn block_text(words: &[(&str, Block)], k: f32) -> Image {
    block_canvas(words, k).into_image()
}

/// `block_text` as a canvas (the promo writer saves it as a PNG).
pub fn block_canvas(words: &[(&str, Block)], k: f32) -> Canvas {
    let (cols, rows, grid) = cells(words);
    let Vec2 { x: w, y: h } = block_size(words);
    let mut c = Canvas::new(w, h, k);
    let at = |x: f32, y: f32| {
        let (col, row) = ((x / CELL) as usize, (y / CELL) as usize);
        (x >= 0.0 && y >= 0.0 && col < cols && row < rows).then(|| grid[row * cols + col]).flatten()
    };
    c.fill(|p| {
        // From the top-left, y down, for the glyph grid; the patterns want y up and positive.
        let (x, y) = (p.x + w / 2.0, h / 2.0 - p.y);
        match at(x, y) {
            Some(m) => m.at(Vec2::new(x, h - y)),
            None if at(x - SHADOW, y - SHADOW).is_some() => [0.0, 0.0, 0.0, 0.55],
            None => [0.0; 4],
        }
    });
    c
}

/// The title logo: "BATTLE" in brick, "TANKS" in steel.
pub const LOGO: [(&str, Block); 2] = [("BATTLE", Block::Brick), ("TANKS", Block::Steel)];

/// Player card frame, `W x H` chunky pixels, greyscale (the card tints it with the player's colour): notched
/// corners, a bright outline, a bevel (light top-left, dark bottom-right) and a dark, slightly see-through fill.
pub const FRAME: (usize, usize) = (36, 22);

pub fn card_frame() -> Image {
    let (w, h) = FRAME;
    let mut c = Canvas::new(w as f32, h as f32, 1.0);
    c.fill(|p| {
        let (x, y) = ((p.x + w as f32 / 2.0) as usize, (h as f32 / 2.0 - p.y) as usize);
        let edge = x.min(w - 1 - x).min(y).min(h - 1 - y);
        let corner = x.min(w - 1 - x) + y.min(h - 1 - y);
        match (edge, corner) {
            // Two-pixel notch at each corner, the outline stepping round it.
            (_, 0 | 1) => [0.0; 4],
            (0, _) | (_, 2) => gray(1.0),
            (1, _) if x == 1 || y == 1 => gray(0.62),
            (1, _) => gray(0.30),
            _ => [0.12, 0.12, 0.12, 0.92],
        }
    });
    let mut img = c.into_image();
    img.sampler = ImageSampler::nearest();
    img
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn block_words_use_their_material() {
        let (cols, rows, g) = cells(&LOGO);
        assert_eq!(rows, 7, "no marks, no extra rows");
        assert_eq!(cols, 67, "BATTLE, 3 columns apart, TANKS");
        let at = |c: usize, r: usize| g[r * cols + c];
        assert_eq!(at(0, 0), Some(Block::Brick), "B's top-left is brick");
        assert_eq!(at(5, 0), None, "space between letters");
        assert_eq!(at(38, 0), Some(Block::Steel), "T of TANKS is steel");
        assert_eq!(at(36, 3), None, "the gap between the words");
        let (cols, _, g) = cells(&[("lan co-op", Block::Water)]);
        assert_eq!(cols, 9 * 6 - 1 - 4, "lower case is upper case, a space is 2 columns");
        assert!(g.iter().flatten().all(|&m| m == Block::Water));
    }

    #[test]
    fn marks_add_rows_above_and_below() {
        let (cols, rows, g) = cells(&[("É", Block::Brick)]);
        assert_eq!((cols, rows), (5, 10), "a mark above: 2 rows and a gap");
        assert_eq!(g[3], Some(Block::Brick), "the acute's top cell");
        assert!(g[2 * cols..3 * cols].iter().all(Option::is_none), "the gap row");
        assert_eq!(g[3 * cols], Some(Block::Brick), "E's top-left, 3 rows down");
        assert_eq!(cells(&[("ÇA", Block::Brick)]).1, 9, "a cedilla: 2 rows under");
        assert_eq!(cells(&[("ŚĘ", Block::Brick)]).1, 12);
    }
}
