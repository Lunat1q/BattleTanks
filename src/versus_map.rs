//! VERSUS maps (ADR 0019, 0021, 0023). A map is its bottom half, in the stage file's cells (`levels`); the top half
//! is it turned 180 degrees, so cell `(c, r)` = cell `(w - 1 - c, h - 1 - r)` and both sides get the same map. Player
//! 1's base, ring and spawn are forced at the bottom middle (as in classic) and turned up for player 2.
//! - NORMAL (26 x 26 cells, the classic field): the hand-drawn `levels/versus/NN.txt` first, then the bottom half of
//!   every classic stage that passes `sound` (owner: stage maps mirrored, so there are plenty).
//! - LARGE (52 x 52, twice as wide and tall; owner: on the small field the first rush decided the round): two whole
//!   classic stages side by side make the bottom half (stage n left of stage n + 1), with an open court round the base
//!   and steel over it; kept if it passes `sound`.
//!
//! Pure, no ECS.

use crate::geom::{CELL, CELLS, SUBS};
use crate::levels::{fits, hard_wall, neighbours, paint, row, steps};
use crate::terrain::{Terrain, Tile};
use std::sync::OnceLock;

const MAPS: &[&str] =
    &[include_str!("../levels/versus/01.txt"), include_str!("../levels/versus/02.txt"), include_str!("../levels/versus/03.txt")];

/// Every map of a size, built once: the same lists on every machine (LAN).
fn all(large: bool) -> &'static [Terrain] {
    static NORMAL: OnceLock<Vec<Terrain>> = OnceLock::new();
    static LARGE: OnceLock<Vec<Terrain>> = OnceLock::new();
    if large {
        return LARGE.get_or_init(|| {
            let n = crate::levels::stage_count();
            (1..=n).filter_map(|a| build(large_half(a, a % n + 1)).ok()).filter(|t| sound(t).is_ok()).collect()
        });
    }
    NORMAL.get_or_init(|| {
        let drawn = MAPS.iter().enumerate().map(|(i, src)| parse(src).unwrap_or_else(|e| panic!("levels/versus/{:02}.txt: {e}", i + 1)));
        let stages = (1..=crate::levels::stage_count()).filter_map(|n| parse(&stage_half(crate::levels::source(n))).ok());
        drawn.chain(stages.filter(|t| sound(t).is_ok())).collect()
    })
}

pub fn count(large: bool) -> usize {
    all(large).len()
}

/// Map `n` of a size (1-based, wraps).
pub fn load(n: usize, large: bool) -> Terrain {
    let maps = all(large);
    let mut ter = maps[(n.max(1) - 1) % maps.len()].clone();
    ter.dirty.clear();
    ter
}

/// A classic stage file's map rows, top first (26 of them, mirrored rows written out).
fn stage_rows(src: &str) -> Vec<Vec<char>> {
    src.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && l.chars().all(|c| ".#@~%-".contains(c)))
        .enumerate()
        .map(|(n, l)| row(l, n).unwrap_or_else(|e| panic!("stage row: {e}")))
        .collect()
}

/// A classic stage file's bottom 13 map rows.
fn stage_half(src: &str) -> String {
    let rows = stage_rows(src);
    rows[rows.len().saturating_sub(CELLS / 2)..].iter().map(|r| r.iter().collect::<String>()).collect::<Vec<_>>().join("\n")
}

/// A LARGE map's bottom half: stage `a` and stage `b`, whole, side by side.
fn large_half(a: usize, b: usize) -> Vec<Vec<char>> {
    let (a, b) = (stage_rows(crate::levels::source(a)), stage_rows(crate::levels::source(b)));
    a.into_iter().zip(b).map(|(l, r)| l.into_iter().chain(r).collect()).collect()
}

/// Player 1's spawn: the tank's bottom-left cell, two tiles left of the base.
fn spawn_cell(ter: &Terrain) -> (usize, usize) {
    (((ter.width() / 2.0 - 40.0) / CELL) as usize, 0)
}

/// The VERSUS map rules (player 2's side follows by symmetry), on a `w` x `h` cell field:
/// - player 1's spawn and the NPC corners reach just under player 2's ring (cells `(w/2 - 1, h - 5)`), bricks open;
/// - every column over the ring has steel between the halfway line and the ring, as in classic, so nobody shoots a
///   base straight down the centre lane;
/// - walking out of any dead end reaches a junction within 4 cells (no pockets), as in classic.
pub fn sound(ter: &Terrain) -> Result<(), String> {
    let (w, h) = (ter.cols() / 2, ter.rows() / 2);
    for spawn in [spawn_cell(ter), (0, 0), (w - 2, 0)] {
        if steps(ter, spawn, hard_wall)[(h - 5) * w + w / 2 - 1].is_none() {
            return Err(format!("{spawn:?} is walled off from the top base"));
        }
    }
    let c = ter.cols() / 2;
    if !(c - 4..c + 4).all(|x| (6..ter.rows() / 2).any(|y| ter.get(x, y) == Tile::Steel)) {
        return Err("centre lane open to the base".into());
    }
    let fit = |x: usize, y: usize| fits(ter, x, y, &hard_wall);
    let ways = |(x, y): (usize, usize)| neighbours(x, y).filter(|&(x, y)| fit(x, y)).collect::<Vec<_>>();
    for (x, y) in (0..w).flat_map(|x| (0..h).map(move |y| (x, y))) {
        if !fit(x, y) || ways((x, y)).len() > 1 {
            continue;
        }
        let (mut prev, mut cur, mut depth) = ((x, y), (x, y), 0);
        while let [next] = ways(cur).into_iter().filter(|&c| c != prev).collect::<Vec<_>>()[..] {
            (prev, cur, depth) = (cur, next, depth + 1);
            if ways(cur).len() > 2 {
                break;
            }
        }
        if depth > 4 {
            return Err(format!("dead end at cell {:?} is {depth} cells deep", (x, y)));
        }
    }
    Ok(())
}

/// A NORMAL map file: its bottom 13 rows of 13 (mirrored) or 26 cells.
pub fn parse(src: &str) -> Result<Terrain, String> {
    let half: Vec<Vec<char>> = src
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with(';'))
        .enumerate()
        .map(|(n, l)| row(l, n))
        .collect::<Result<_, _>>()?;
    if half.len() != CELLS / 2 {
        return Err(format!("{} rows, want {} (the bottom half)", half.len(), CELLS / 2));
    }
    build(half)
}

/// A bottom half (rows of cells, top first; as many rows as half its width) -> the whole point-symmetric field.
fn build(half: Vec<Vec<char>>) -> Result<Terrain, String> {
    let top = half.iter().rev().map(|r| r.iter().rev().copied().collect());
    let mut ter = paint(&top.chain(half.iter().cloned()).collect::<Vec<_>>())?;
    let (cols, rows) = (ter.cols(), ter.rows());
    if cols != rows {
        return Err(format!("{} x {} cells, want a square", cols / 2, rows / 2));
    }
    let mid = cols / 2;
    if cols > SUBS {
        // LARGE: the stages' edges meet under the base, so give it an open court (2 cells round the ring, 3 over it)
        // and a 4-cell steel bar on top, as classic stages have.
        for y in 0..12 {
            for x in mid - 8..mid + 8 {
                ter.set(x, y, Tile::Empty);
            }
        }
        for y in 12..14 {
            for x in mid - 4..mid + 4 {
                ter.set(x, y, Tile::Steel);
            }
        }
    }
    // Player 1's spawn, base and NPC corners clear, its ring brick; then the bottom half turned up.
    let spawn = spawn_cell(&ter).0 * 2;
    for y in 0..4 {
        for x in (0..4).chain(spawn..spawn + 4).chain(mid - 2..mid + 2).chain(cols - 4..cols) {
            ter.set(x, y, Tile::Empty);
        }
    }
    ter.set_base_ring(Tile::Brick);
    for y in 0..rows / 2 {
        for x in 0..cols {
            ter.set(cols - 1 - x, rows - 1 - y, ter.get(x, y));
        }
    }
    Ok(ter)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_map_is_point_symmetric_ringed_and_sound() {
        for large in [false, true] {
            for n in 1..=count(large) {
                let ter = load(n, large);
                let side = if large { 2 * SUBS } else { SUBS };
                assert_eq!((ter.cols(), ter.rows()), (side, side), "map {n}");
                for (x, y) in (0..side).flat_map(|x| (0..side).map(move |y| (x, y))) {
                    assert_eq!(ter.get(x, y), ter.get(side - 1 - x, side - 1 - y), "map {n}: sub-cell {x},{y}");
                }
                assert!(ter.base_ring().all(|(x, y)| ter.get(x, y) == Tile::Brick), "map {n}");
                assert_eq!(sound(&ter), Ok(()), "map {n}");
            }
        }
        for (i, src) in MAPS.iter().enumerate() {
            assert_eq!(sound(&parse(src).unwrap()), Ok(()), "levels/versus/{:02}.txt", i + 1);
        }
        assert!(
            parse(
                "..
"
            )
            .is_err()
        );
    }

    #[test]
    fn classic_stages_add_maps() {
        let report: Vec<String> = (1..=crate::levels::stage_count())
            .map(|n| format!("stage {n}: {:?}", parse(&stage_half(crate::levels::source(n))).and_then(|t| sound(&t))))
            .collect();
        assert!(
            count(false) >= MAPS.len() + 8,
            "{}",
            report.join(
                "
"
            )
        );
        assert_eq!(stage_half(crate::levels::source(1)).lines().count(), CELLS / 2);
    }

    #[test]
    fn stage_pairs_make_large_maps() {
        let n = crate::levels::stage_count();
        let report: Vec<String> =
            (1..=n).map(|a| format!("stages {a} + {}: {:?}", a % n + 1, build(large_half(a, a % n + 1)).and_then(|t| sound(&t)))).collect();
        assert!(
            count(true) >= 12,
            "{}",
            report.join(
                "
"
            )
        );
        let half = large_half(1, 2);
        assert_eq!((half.len(), half[0].len()), (CELLS, 2 * CELLS), "two stages side by side");
        let ter = load(1, true);
        assert_eq!(spawn_cell(&ter), (21, 0), "two tiles left of the base");
        let mid = ter.cols() / 2;
        assert!((mid - 4..mid + 4).all(|x| ter.get(x, 12) == Tile::Steel), "steel over the base");
    }

    #[test]
    fn no_free_shot_from_a_spawn_into_the_other_base() {
        // A spawn's straight lines (its columns up, its rows across) never cross the other base, map or not.
        for field in [crate::geom::FIELD, 2.0 * crate::geom::FIELD] {
            let (spawn, _) = crate::game::versus::spawns(field)[0];
            let base = crate::game::versus::bases(field)[1];
            let (s, b) = (crate::geom::rect_at(spawn, 16.0), crate::geom::rect_at(base, 16.0));
            assert!(s.max.x <= b.min.x || b.max.x <= s.min.x, "column, field {field}");
            assert!(s.max.y <= b.min.y || b.max.y <= s.min.y, "row, field {field}");
        }
    }
}
