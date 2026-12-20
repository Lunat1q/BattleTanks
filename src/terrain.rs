//! Destructible terrain: 52 sub-cells (4x4 units) wide, 52 tall on a classic stage, taller in City Run; a LARGE VERSUS
//! field is 104 x 104.
//! Pure logic, rendered by `gfx::world`.

use crate::geom::{Dir, SUB, SUBS};
use bevy::math::Rect;
use bevy::prelude::Resource;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Tile {
    #[default]
    Empty,
    Brick,
    Steel,
    Water,
    Trees,
    Ice,
    /// City Run fortress wall: blocks everything, never breaks.
    Wall,
    /// Fortress gate: like `Wall` until its bastion's turrets are destroyed.
    Gate,
    /// City Run secret stash core: looks and blocks like brick, but only a player's shell breaks it, so enemy fire
    /// never opens a secret by accident.
    Secret,
}

impl Tile {
    pub const ALL: [Tile; 9] =
        [Tile::Empty, Tile::Brick, Tile::Steel, Tile::Water, Tile::Trees, Tile::Ice, Tile::Wall, Tile::Gate, Tile::Secret];

    pub fn blocks_tank(self) -> bool {
        matches!(self, Tile::Brick | Tile::Steel | Tile::Water | Tile::Wall | Tile::Gate | Tile::Secret)
    }
    pub fn blocks_bullet(self) -> bool {
        matches!(self, Tile::Brick | Tile::Steel | Tile::Wall | Tile::Gate | Tile::Secret)
    }
    fn unbreakable(self) -> bool {
        matches!(self, Tile::Wall | Tile::Gate)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Impact {
    Brick,
    Steel,
    Edge,
}

#[derive(Resource, Clone)]
pub struct Terrain {
    pub(crate) tiles: Vec<Tile>,
    /// Sub-cell columns: 52 (`SUBS`), 104 on a LARGE VERSUS field.
    pub(crate) cols: usize,
    /// Sub-cell rows (52 on a classic stage).
    pub(crate) rows: usize,
    /// Sub-cells changed since the renderer last looked.
    pub dirty: Vec<(usize, usize)>,
    /// Sub-cell row where base 0 and its ring start: 0, but BOOT CAMP's HQ sits on its tall map's top screen.
    pub base_y: usize,
}

impl Default for Terrain {
    fn default() -> Self {
        Terrain::new(SUBS)
    }
}

impl Terrain {
    /// The classic width, `rows` tall.
    pub fn new(rows: usize) -> Self {
        Terrain::sized(SUBS, rows)
    }

    pub fn sized(cols: usize, rows: usize) -> Self {
        Terrain { tiles: vec![Tile::Empty; cols * rows], cols, rows, dirty: Vec::new(), base_y: 0 }
    }

    pub fn rows(&self) -> usize {
        self.rows
    }

    pub fn cols(&self) -> usize {
        self.cols
    }

    /// Width in field units (`FIELD` but on a LARGE VERSUS field).
    pub fn width(&self) -> f32 {
        self.cols as f32 * SUB
    }

    /// Height in field units.
    pub fn height(&self) -> f32 {
        self.rows as f32 * SUB
    }

    /// Sub-cell index range `[x0, x1) x [y0, y1)` strictly overlapped by `r`, clamped to the grid.
    fn span(&self, r: Rect) -> (usize, usize, usize, usize) {
        let lo = |v: f32, n: usize| ((v / SUB).floor().max(0.0) as usize).min(n);
        let hi = |v: f32, n: usize| ((v / SUB).ceil().max(0.0) as usize).min(n);
        (lo(r.min.x, self.cols), hi(r.max.x, self.cols), lo(r.min.y, self.rows), hi(r.max.y, self.rows))
    }

    fn outside(&self, r: Rect) -> bool {
        r.min.x < 0.0 || r.min.y < 0.0 || r.max.x > self.width() || r.max.y > self.height()
    }

    /// Every sub-cell, e.g. to mark the whole map dirty for the renderer.
    pub fn cells(&self) -> impl Iterator<Item = (usize, usize)> + use<> {
        let (cols, rows) = (self.cols, self.rows);
        (0..rows).flat_map(move |y| (0..cols).map(move |x| (x, y)))
    }

    pub fn get(&self, x: usize, y: usize) -> Tile {
        self.tiles[y * self.cols + x]
    }

    pub fn set(&mut self, x: usize, y: usize, t: Tile) {
        let cell = &mut self.tiles[y * self.cols + x];
        if *cell != t {
            *cell = t;
            self.dirty.push((x, y));
        }
    }

    /// Tile under a field position (for ice checks).
    pub fn at(&self, x: f32, y: f32) -> Tile {
        if !(0.0..self.width()).contains(&x) || !(0.0..self.height()).contains(&y) {
            return Tile::Empty;
        }
        self.get((x / SUB) as usize, (y / SUB) as usize)
    }

    /// Only alter the requested material inside a boss impact or ice trail.
    pub fn replace_in(&mut self, r: Rect, from: Tile, to: Tile) {
        let (x0, x1, y0, y1) = self.span(r);
        for y in y0..y1 {
            for x in x0..x1 {
                if self.get(x, y) == from {
                    self.set(x, y, to)
                }
            }
        }
    }

    pub fn blocks_tank(&self, r: Rect) -> bool {
        self.blocks(r, false)
    }

    /// `blocks_tank`, except that a `swimmer` (star level 4) drives over water.
    pub fn blocks(&self, r: Rect, swimmer: bool) -> bool {
        if self.outside(r) {
            return true;
        }
        let (x0, x1, y0, y1) = self.span(r);
        (y0..y1).any(|y| (x0..x1).any(|x| self.get(x, y).blocks_tank() && !(swimmer && self.get(x, y) == Tile::Water)))
    }

    /// Inside the field, and every tank-blocking cell under `r` is `tile` (an enemy reads "brick only" as diggable).
    pub fn only(&self, r: Rect, tile: Tile) -> bool {
        let (x0, x1, y0, y1) = self.span(r);
        !self.outside(r) && (y0..y1).all(|y| (x0..x1).all(|x| !self.get(x, y).blocks_tank() || self.get(x, y) == tile))
    }

    /// Bullet rectangle `r` travelling `dir`. On contact, destroys a 16-wide strip (4 deep, 8 with
    /// `power`, which also breaks steel) and reports what was hit. Only a `player` shell breaks `Secret`.
    pub fn bullet_hit(&mut self, r: Rect, dir: Dir, power: bool, player: bool) -> Option<Impact> {
        if self.outside(r) {
            return Some(Impact::Edge);
        }
        let row = self.first_row(r, dir, Tile::blocks_bullet)?;
        let across = self.across(r, dir);
        let steel_hit = across.clone().any(|c| self.lane_tile(dir, row, c) == Tile::Steel);
        let hard_hit = across.clone().any(|c| self.lane_tile(dir, row, c).unbreakable());
        self.clear_strip(r, dir, row, if power { 2 } else { 1 }, |t| match t {
            Tile::Brick => true,
            Tile::Steel => power,
            Tile::Secret => player,
            _ => false,
        });
        Some(if hard_hit || (steel_hit && !power) { Impact::Steel } else { Impact::Brick })
    }

    /// A star-level-3 shell `r` travelling `dir` through trees: clears a 16-wide, 8-deep strip of them (one map cell)
    /// from the first tree row it touches. True if it found trees. The shell flies on, and the caller lets it cut once.
    pub fn cut_trees(&mut self, r: Rect, dir: Dir) -> bool {
        if self.outside(r) {
            return false;
        }
        let Some(row) = self.first_row(r, dir, |t| t == Tile::Trees) else { return false };
        self.clear_strip(r, dir, row, 2, |t| t == Tile::Trees);
        true
    }

    /// Tile at `along` (row for vertical travel, column for horizontal) and `cross` (the other axis).
    fn lane_tile(&self, dir: Dir, along: usize, cross: usize) -> Tile {
        if dir.is_vertical() { self.get(cross, along) } else { self.get(along, cross) }
    }

    /// Sub-cells `r` covers across its travel.
    fn across(&self, r: Rect, dir: Dir) -> std::ops::Range<usize> {
        let (x0, x1, y0, y1) = self.span(r);
        if dir.is_vertical() { x0..x1 } else { y0..y1 }
    }

    /// The row (along travel) nearest `r`'s back where it covers a tile matching `hit`.
    fn first_row(&self, r: Rect, dir: Dir, hit: impl Fn(Tile) -> bool) -> Option<usize> {
        let (x0, x1, y0, y1) = self.span(r);
        let along: Vec<usize> = match dir {
            Dir::Up => (y0..y1).collect(),
            Dir::Down => (y0..y1).rev().collect(),
            Dir::Right => (x0..x1).collect(),
            Dir::Left => (x0..x1).rev().collect(),
        };
        along.into_iter().find(|&a| self.across(r, dir).any(|c| hit(self.lane_tile(dir, a, c))))
    }

    /// Empties the tiles `clear` picks in the 16-wide strip centred on `r`, `depth` rows from `row` along `dir`.
    fn clear_strip(&mut self, r: Rect, dir: Dir, row: usize, depth: isize, clear: impl Fn(Tile) -> bool) {
        let center = if dir.is_vertical() { r.center().x } else { r.center().y };
        let (s0, s1) = if dir.is_vertical() {
            let (a, b, _, _) = self.span(Rect::new(center - 8.0, 0.0, center + 8.0, 1.0));
            (a, b)
        } else {
            let (_, _, a, b) = self.span(Rect::new(0.0, center - 8.0, 1.0, center + 8.0));
            (a, b)
        };
        let step: isize = if matches!(dir, Dir::Up | Dir::Right) { 1 } else { -1 };
        let along_len = if dir.is_vertical() { self.rows } else { self.cols };
        for d in 0..depth {
            let a = row as isize + step * d;
            if !(0..along_len as isize).contains(&a) {
                continue;
            }
            for c in s0..s1 {
                let (x, y) = if dir.is_vertical() { (c, a as usize) } else { (a as usize, c) };
                if clear(self.get(x, y)) {
                    self.set(x, y, Tile::Empty);
                }
            }
        }
    }

    /// Sub-cells of the wall ring around base 0 (bottom middle: x 96..112, y 0..16 on a classic field), `base_y`
    /// not counted.
    pub fn base_ring(&self) -> impl Iterator<Item = (usize, usize)> + use<> {
        let c = self.cols / 2;
        (0..6).flat_map(move |y| (c - 4..c + 4).map(move |x| (x, y))).filter(move |&(x, y)| !((c - 2..c + 2).contains(&x) && y < 4))
    }

    pub fn set_base_ring(&mut self, t: Tile) {
        self.set_ring(0, t);
    }

    /// Centre of base 0 (`base_y` up from the classic spot).
    pub fn base_pos(&self) -> bevy::math::Vec2 {
        bevy::math::Vec2::new(self.width() / 2.0, self.base_y as f32 * SUB + 8.0)
    }

    /// The ring of base `side`: 0 bottom (`base_y` up), 1 the VERSUS top base (the bottom ring turned 180 degrees).
    pub fn set_ring(&mut self, side: usize, t: Tile) {
        for (x, y) in self.ring(side) {
            self.set(x, y, t);
        }
    }

    fn ring(&self, side: usize) -> Vec<(usize, usize)> {
        let (cols, rows, up) = (self.cols, self.rows, self.base_y);
        self.base_ring().map(|(x, y)| if side == 0 { (x, y + up) } else { (cols - 1 - x, rows - 1 - y) }).collect()
    }

    /// `bullet_hit`, but the ring of base `spare` keeps every tile: a VERSUS side's shells never chip its own ring
    /// (owner). The 16-wide strip a shell clears reaches 6 units past its own lane, so a shot skimming past the ring
    /// took bricks off it.
    pub fn bullet_hit_sparing(&mut self, r: Rect, dir: Dir, power: bool, player: bool, spare: Option<usize>) -> Option<Impact> {
        let kept: Vec<_> = spare.map(|s| self.ring(s).into_iter().map(|(x, y)| (x, y, self.get(x, y))).collect()).unwrap_or_default();
        let hit = self.bullet_hit(r, dir, power, player);
        for (x, y, t) in kept {
            self.set(x, y, t);
        }
        hit
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::{FIELD, rect_at};
    use bevy::math::Vec2;

    fn wall(t: Tile, rows: std::ops::Range<usize>) -> Terrain {
        let mut ter = Terrain::default();
        for y in rows {
            for x in 0..SUBS {
                ter.set(x, y, t);
            }
        }
        ter
    }

    #[test]
    fn bullet_digs_a_tank_wide_strip() {
        let mut ter = wall(Tile::Brick, 10..14);
        // Bullet moving up at x = 72, its top edge just entering row 10 (y = 40).
        let hit = ter.bullet_hit(rect_at(Vec2::new(72.0, 39.0), 4.0), Dir::Up, false, true);
        assert_eq!(hit, Some(Impact::Brick));
        for x in 16..20 {
            assert_eq!(ter.get(x, 10), Tile::Empty, "column {x}");
            assert_eq!(ter.get(x, 11), Tile::Brick);
        }
        assert_eq!(ter.get(15, 10), Tile::Brick);
        assert_eq!(ter.get(20, 10), Tile::Brick);
    }

    #[test]
    fn only_players_break_secrets() {
        let mut ter = wall(Tile::Secret, 10..12);
        let r = rect_at(Vec2::new(72.0, 39.0), 4.0);
        assert_eq!(ter.bullet_hit(r, Dir::Up, true, false), Some(Impact::Brick), "an enemy shell pops on it");
        assert_eq!(ter.get(17, 10), Tile::Secret);
        assert_eq!(ter.bullet_hit(r, Dir::Up, false, true), Some(Impact::Brick));
        assert_eq!(ter.get(17, 10), Tile::Empty);
        assert!(ter.blocks_tank(rect_at(Vec2::new(72.0, 46.0), 16.0)));
    }

    #[test]
    fn steel_needs_power() {
        let mut ter = wall(Tile::Steel, 10..12);
        let r = rect_at(Vec2::new(72.0, 39.0), 4.0);
        assert_eq!(ter.bullet_hit(r, Dir::Up, false, true), Some(Impact::Steel));
        assert_eq!(ter.get(17, 10), Tile::Steel);
        assert_eq!(ter.bullet_hit(r, Dir::Up, true, true), Some(Impact::Brick));
        assert_eq!(ter.get(17, 10), Tile::Empty);
        assert_eq!(ter.get(17, 11), Tile::Empty, "power digs two rows");
    }

    #[test]
    fn water_blocks_tanks_not_bullets() {
        let mut ter = wall(Tile::Water, 10..12);
        assert!(ter.blocks_tank(rect_at(Vec2::new(72.0, 36.0), 16.0)));
        assert_eq!(ter.bullet_hit(rect_at(Vec2::new(72.0, 42.0), 4.0), Dir::Up, false, true), None);
    }

    #[test]
    fn swimmers_cross_water_only() {
        let mut ter = wall(Tile::Water, 10..12);
        let r = rect_at(Vec2::new(72.0, 44.0), 16.0);
        assert!(ter.blocks(r, false));
        assert!(!ter.blocks(r, true));
        ter.set(17, 10, Tile::Brick);
        assert!(ter.blocks(r, true), "bricks still stop a swimmer");
    }

    #[test]
    fn a_power_shell_cuts_one_cell_of_trees() {
        let mut ter = wall(Tile::Trees, 10..16);
        let r = rect_at(Vec2::new(72.0, 37.0), 4.0);
        assert!(!ter.cut_trees(r, Dir::Up), "not in the trees yet");
        let r = rect_at(Vec2::new(72.0, 41.0), 4.0);
        assert!(ter.cut_trees(r, Dir::Up));
        for x in 16..20 {
            assert_eq!(ter.get(x, 10), Tile::Empty, "column {x}");
            assert_eq!(ter.get(x, 11), Tile::Empty);
            assert_eq!(ter.get(x, 12), Tile::Trees, "only the first cell goes");
        }
        assert_eq!(ter.get(15, 10), Tile::Trees);
        assert_eq!(ter.bullet_hit(r, Dir::Up, true, true), None, "trees never stop a shell");
    }

    #[test]
    fn field_edge_stops_everything() {
        let mut ter = Terrain::default();
        assert!(ter.blocks_tank(rect_at(Vec2::new(7.0, 100.0), 16.0)));
        assert!(!ter.blocks_tank(rect_at(Vec2::new(8.0, 100.0), 16.0)));
        assert_eq!(ter.bullet_hit(rect_at(Vec2::new(100.0, 207.0), 4.0), Dir::Up, false, true), Some(Impact::Edge));
    }

    #[test]
    fn tall_terrain_and_fortress_walls() {
        let mut ter = Terrain::new(SUBS * 3);
        assert_eq!(ter.height(), FIELD * 3.0);
        assert!(!ter.blocks_tank(rect_at(Vec2::new(100.0, 500.0), 16.0)), "above a classic field is still inside");
        for x in 0..SUBS {
            ter.set(x, 100, Tile::Wall);
            ter.set(x, 101, Tile::Gate);
        }
        // Even a power bullet only sparks off a fortress wall and leaves it standing.
        assert_eq!(ter.bullet_hit(rect_at(Vec2::new(72.0, 399.0), 4.0), Dir::Up, true, true), Some(Impact::Steel));
        assert_eq!(ter.get(17, 100), Tile::Wall);
        assert_eq!(ter.get(17, 101), Tile::Gate);
        assert!(ter.blocks_tank(rect_at(Vec2::new(72.0, 400.0), 16.0)));
        assert_eq!(ter.bullet_hit(rect_at(Vec2::new(100.0, FIELD * 3.0 - 1.0), 4.0), Dir::Up, false, true), Some(Impact::Edge));
    }

    #[test]
    fn a_side_never_chips_its_own_ring() {
        // A shell flying right just over base 0's ring (rows 0..6) into a brick over it: its strip reaches the ring.
        let fresh = || {
            let mut ter = Terrain::default();
            ter.set_ring(0, Tile::Brick);
            ter.set(25, 7, Tile::Brick);
            ter
        };
        let shot = |ter: &mut Terrain, spare| ter.bullet_hit_sparing(rect_at(Vec2::new(101.0, 30.0), 4.0), Dir::Right, false, false, spare);
        let ring = |ter: &Terrain| ter.ring(0).iter().filter(|&&(x, y)| ter.get(x, y) == Tile::Brick).count();
        let mut ter = fresh();
        assert_eq!(shot(&mut ter, None), Some(Impact::Brick));
        assert!(ring(&ter) < 32, "anyone else's shell chips it");
        let mut ter = fresh();
        assert_eq!(shot(&mut ter, Some(0)), Some(Impact::Brick));
        assert_eq!(ring(&ter), 32, "its own side's doesn't");
        assert_eq!(ter.get(25, 7), Tile::Empty, "the brick it hit still breaks");
    }

    #[test]
    fn base_ring_surrounds_base() {
        let ring: Vec<_> = Terrain::default().base_ring().collect();
        assert_eq!(ring.len(), 8 * 6 - 4 * 4);
        assert!(!ring.contains(&(25, 2)));
        assert!(ring.contains(&(23, 0)) && ring.contains(&(25, 5)));
        let large = Terrain::sized(2 * SUBS, 2 * SUBS);
        assert!(large.base_ring().all(|(x, _)| (48..56).contains(&x)), "round the middle of a wide field");
        assert_eq!(large.base_pos(), Vec2::new(2.0 * FIELD / 2.0, 8.0));
    }
}
