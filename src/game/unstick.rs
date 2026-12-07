//! A blocked enemy looks around before it turns: open ground first, else brick it can shoot through (it digs
//! itself out), else the old random turn. Spinning on the spot shooting everywhere looked broken (owner).

use crate::geom::{Dir, SUB, rect_at, snap};
use crate::terrain::{Terrain, Tile};
use bevy::math::Vec2;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Way {
    Open,
    /// Only brick in the way: shells clear it.
    Brick,
    Shut,
}

/// What lies one sub-cell ahead of a `size` tank at `pos` if it turned to `dir`. A turn snaps the old axis to the
/// grid (`tank::drive`), so the probe does too.
pub fn way(terrain: &Terrain, pos: Vec2, size: f32, current: Dir, dir: Dir) -> Way {
    let p = match (current.is_vertical(), dir.is_vertical()) {
        (true, false) => Vec2::new(pos.x, snap(pos.y)),
        (false, true) => Vec2::new(snap(pos.x), pos.y),
        _ => pos,
    };
    let r = rect_at(p + dir.vec() * SUB, size);
    if !terrain.blocks_tank(r) {
        Way::Open
    } else if terrain.only(r, Tile::Brick) {
        Way::Brick
    } else {
        Way::Shut
    }
}

/// Heading for a blocked tank: `preferred` (the usual pick) if it's open, else another open way, else keep digging
/// the brick ahead, else turn to brick, else `preferred`. `ways` by `Dir::ALL`; the way ahead never counts as open
/// (something stopped the tank there: another tank, the view's edge). `roll` in [0, 1).
pub fn unstick(ways: [Way; 4], current: Dir, preferred: Dir, roll: f32) -> Dir {
    let way = |d: Dir| {
        let w = ways[Dir::ALL.iter().position(|&a| a == d).unwrap()];
        if d == current && w == Way::Open { Way::Shut } else { w }
    };
    let pick = |w: Way| {
        if way(preferred) == w {
            return Some(preferred);
        }
        let all: Vec<Dir> = Dir::ALL.into_iter().filter(|&d| way(d) == w).collect();
        (!all.is_empty()).then(|| all[(roll * all.len() as f32) as usize % all.len()])
    };
    if let Some(d) = pick(Way::Open) {
        return d;
    }
    if way(current) == Way::Brick {
        return current;
    }
    pick(Way::Brick).unwrap_or(preferred)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn box_at(c: Vec2, wall: Tile) -> Terrain {
        // A tank-sized hole (16x16) at `c` with a 1-cell ring of `wall`.
        let mut t = Terrain::default();
        let (x0, y0) = (((c.x - 16.0) / SUB) as usize, ((c.y - 16.0) / SUB) as usize);
        for y in y0..y0 + 8 {
            for x in x0..x0 + 8 {
                let inside = (x0 + 2..x0 + 6).contains(&x) && (y0 + 2..y0 + 6).contains(&y);
                if !inside {
                    t.set(x, y, wall);
                }
            }
        }
        t
    }

    fn ways(t: &Terrain, c: Vec2, current: Dir) -> [Way; 4] {
        Dir::ALL.map(|d| way(t, c, 16.0, current, d))
    }

    #[test]
    fn a_buried_tank_digs_instead_of_spinning() {
        let c = Vec2::new(104.0, 104.0);
        let t = box_at(c, Tile::Brick);
        let w = ways(&t, c, Dir::Down);
        assert!(w.iter().all(|&w| w == Way::Brick), "{w:?}");
        for i in 0..10 {
            assert_eq!(unstick(w, Dir::Down, Dir::Left, i as f32 / 10.0), Dir::Down, "keeps shooting the same wall");
        }
    }

    #[test]
    fn open_ground_wins_and_steel_is_never_dug() {
        let c = Vec2::new(104.0, 104.0);
        let mut t = box_at(c, Tile::Steel);
        for x in 28..30 {
            for y in 24..28 {
                t.set(x, y, Tile::Empty); // the right side opens
            }
        }
        let w = ways(&t, c, Dir::Down);
        assert_eq!(w, [Way::Shut, Way::Shut, Way::Shut, Way::Open], "Dir::ALL = up, down, left, right");
        assert_eq!(unstick(w, Dir::Down, Dir::Left, 0.0), Dir::Right);
        // Steel all round but brick on the left: turn to the brick.
        let mut t = box_at(c, Tile::Steel);
        for y in 24..28 {
            t.set(22, y, Tile::Brick);
            t.set(23, y, Tile::Brick);
        }
        assert_eq!(unstick(ways(&t, c, Dir::Down), Dir::Down, Dir::Up, 0.5), Dir::Left);
    }

    #[test]
    fn stopped_by_a_tank_it_turns_away() {
        let w = [Way::Open; 4];
        assert_eq!(unstick(w, Dir::Down, Dir::Down, 0.0), Dir::Up, "ahead counts as shut");
        assert_eq!(unstick(w, Dir::Down, Dir::Left, 0.0), Dir::Left, "the usual pick when it's open");
    }
}
