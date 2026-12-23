//! Where a district boss drives between its attacks: it picks a spot it can shoot a player from, by its own taste
//! (`rules::BossStyle`), and takes the quickest way there for its whole 32-unit hull. Brick is ground it can crush
//! (`tank::drive`), only slower; steel, water, walls and other tanks are not. `Route` holds everything the next
//! decision needs (it rides in the LAN snapshot), so the way itself is worked out afresh and never stored.

use crate::game::bot::{SLACK, clear_shot, in_line};
use crate::geom::{CELL, Dir, FIELD, overlaps};
use crate::rng::Rng;
use crate::rules::{BOSS_EVADE_HITS, BossStyle};
use crate::terrain::{Terrain, Tile};
use bevy::math::{Rect, Vec2};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// Side of the hull in cells, and the cells across the field its bottom-left corner fits on.
const HULL: usize = 4;
const W: usize = crate::geom::CELLS - HULL + 1;
/// Cost of a cell of open ground and of a turn, beside `BossStyle::crush` for a cell with brick under the hull.
const OPEN: u32 = 3;
const TURN: u32 = 2;
/// This near a cell's centre counts as on it: a slow frame's drive. The turn snaps the rest.
const ON_CELL: f32 = 2.0;
/// Longest wait before it looks at its way again, and the pause between looks while it stands and aims.
const LOOK: f32 = 0.2;
const AIM_LOOK: f32 = 0.1;
/// Seconds it drives for a new spot before anything but a hit changes its mind; and an evasive move's length.
const STICK: f32 = 0.6;
const EVADE: f32 = 1.5;

/// Bottom-left cell of the hull: column, row of the whole map.
pub type Cell = (usize, usize);

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Route {
    pub goal: Option<Cell>,
    /// Seconds before it picks another spot.
    pub keep: f32,
    /// Seconds it may still stand and shoot on this pick, on the way or on the spot; below 0 it is evading.
    pub stand: f32,
    /// Odometer reading at the end of this straight.
    pub leg: f32,
    /// HP when it picked the spot: losing `BOSS_EVADE_HITS` since sends an evasive boss off early.
    pub hp: u32,
    /// Spots picked so far.
    pub picks: u8,
}

pub fn centre((x, y): Cell) -> Vec2 {
    Vec2::new(x as f32, y as f32) * CELL + Vec2::splat(HULL as f32 * CELL / 2.0)
}

fn hull(c: Cell) -> Rect {
    Rect::from_center_size(centre(c), Vec2::splat(HULL as f32 * CELL))
}

/// What a boss can drive on in the view: cost per hull cell, 0 = shut.
pub struct Ground {
    row0: usize,
    cost: Vec<u32>,
}

impl Ground {
    pub fn new(ter: &Terrain, bottom: f32, tanks: &[Rect], crush: u32) -> Self {
        let row0 = (bottom / CELL).ceil() as usize;
        let rows = (((bottom + FIELD) / CELL).floor() as usize + 1).saturating_sub(HULL + row0);
        let cost = (0..rows * W)
            .map(|i| {
                let r = hull((i % W, row0 + i / W));
                match ter.blocks_tank(r) {
                    _ if tanks.iter().any(|&t| overlaps(t, r)) => 0,
                    false => OPEN,
                    true if ter.only(r, Tile::Brick) => crush,
                    true => 0,
                }
            })
            .collect();
        Ground { row0, cost }
    }

    fn index(&self, (x, y): Cell) -> Option<usize> {
        let i = y.checked_sub(self.row0)? * W + x;
        (x < W && i < self.cost.len()).then_some(i)
    }

    fn cell(&self, i: usize) -> Cell {
        (i % W, self.row0 + i / W)
    }

    fn open(&self, c: Cell) -> bool {
        self.index(c).is_some_and(|i| self.cost[i] > 0)
    }

    fn shut(&mut self, c: Option<Cell>) {
        if let Some(i) = c.and_then(|c| self.index(c)) {
            self.cost[i] = 0;
        }
    }

    /// Cells it can drive to from `pos`.
    pub fn room(&self, pos: Vec2) -> usize {
        let ways = Ways::new(self, nearest(self, pos), Dir::Down);
        (0..self.cost.len()).filter(|&i| ways.cost(i).is_some()).count()
    }
}

fn beside((x, y): Cell, d: Dir) -> Option<Cell> {
    Some(match d {
        Dir::Up => (x, y + 1),
        Dir::Down => (x, y.checked_sub(1)?),
        Dir::Left => (x.checked_sub(1)?, y),
        Dir::Right => (x + 1, y),
    })
}

fn opposite(d: Dir) -> Dir {
    match d {
        Dir::Up => Dir::Down,
        Dir::Down => Dir::Up,
        Dir::Left => Dir::Right,
        Dir::Right => Dir::Left,
    }
}

/// The cell under `pos`, or the open one nearest it when a rush left the hull between cells.
fn nearest(ground: &Ground, pos: Vec2) -> Cell {
    let at = ((pos - Vec2::splat(HULL as f32 * CELL / 2.0)) / CELL).max(Vec2::ZERO);
    let round = (at.x.round() as usize, at.y.round() as usize);
    if ground.open(round) {
        return round;
    }
    let (x, y) = (at.x as usize, at.y as usize);
    [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)]
        .into_iter()
        .filter(|&c| ground.open(c))
        .min_by(|&a, &b| centre(a).distance_squared(pos).total_cmp(&centre(b).distance_squared(pos)))
        .unwrap_or(round)
}

/// The cell it reaches next the way it drives, or the one it is on.
fn ahead(ground: &Ground, pos: Vec2, dir: Dir) -> Cell {
    let here = nearest(ground, pos);
    let gone = (pos - centre(here)).dot(dir.vec());
    beside(here, dir).filter(|&c| gone > ON_CELL && ground.open(c)).unwrap_or(here)
}

/// Cheapest ways from one cell to all others, per heading on arrival: turns cost, so it drives straight runs.
struct Ways {
    dist: Vec<u32>,
    from: Vec<usize>,
    start: usize,
}

impl Ways {
    fn new(ground: &Ground, start: Cell, facing: Dir) -> Self {
        let face = |d: Dir| Dir::ALL.iter().position(|&a| a == d).unwrap();
        let mut ways = Ways { dist: vec![u32::MAX; ground.cost.len() * 4], from: vec![usize::MAX; ground.cost.len() * 4], start: 0 };
        let Some(i) = ground.index(start) else { return ways };
        ways.start = i * 4 + face(facing);
        ways.dist[ways.start] = 0;
        let mut todo = BinaryHeap::from([Reverse((0, ways.start))]);
        while let Some(Reverse((d, s))) = todo.pop() {
            if d > ways.dist[s] {
                continue;
            }
            for (k, dir) in Dir::ALL.into_iter().enumerate() {
                let Some(n) = beside(ground.cell(s / 4), dir).and_then(|c| ground.index(c)).filter(|&n| ground.cost[n] > 0) else {
                    continue;
                };
                let (to, cost) = (n * 4 + k, d + ground.cost[n] + if k == s % 4 { 0 } else { TURN });
                if cost < ways.dist[to] {
                    (ways.dist[to], ways.from[to]) = (cost, s);
                    todo.push(Reverse((cost, to)));
                }
            }
        }
        ways
    }

    fn arrival(&self, i: usize) -> usize {
        (i * 4..i * 4 + 4).min_by_key(|&s| self.dist[s]).unwrap()
    }

    fn cost(&self, i: usize) -> Option<u32> {
        Some(self.dist[self.arrival(i)]).filter(|&d| d < u32::MAX)
    }

    /// First heading towards cell `i` and how many cells it runs straight. `None`: it is there, or can't get there.
    fn first(&self, i: usize) -> Option<(Dir, usize)> {
        let mut s = self.arrival(i);
        let (mut last, mut run) = (None, 0);
        self.cost(i)?;
        while s != self.start {
            run = if last == Some(s % 4) { run + 1 } else { 1 };
            last = Some(s % 4);
            s = self.from[s];
        }
        Some((Dir::ALL[last?], run))
    }
}

/// A boss about to decide.
pub struct Hull {
    pub pos: Vec2,
    pub dir: Dir,
    pub blocked: bool,
    pub odometer: f32,
    pub hp: u32,
}

/// Heading (`None`: stand), the way to face, and seconds until the next look.
pub type Order = (Option<Dir>, Dir, f32);

/// `players` in spawn order (centre, facing); `tanks`: everyone else's hull.
pub fn decide(
    route: &mut Route,
    style: &BossStyle,
    me: &Hull,
    ter: &Terrain,
    bottom: f32,
    players: &[(Vec2, Dir)],
    tanks: &[Rect],
    rng: &mut Rng,
) -> Order {
    let mut ground = Ground::new(ter, bottom, tanks, style.crush);
    let mut here = ahead(&ground, me.pos, me.dir);
    if me.blocked {
        // Something it didn't plan for stands there (a tank just arrived): count that cell as shut and go another way.
        let off = (me.pos - centre(here)).dot(me.dir.vec());
        if off < -0.01 {
            ground.shut(Some(here));
            here = beside(here, opposite(me.dir)).unwrap_or(here);
        } else {
            ground.shut(beside(here, me.dir));
        }
    }
    let ways = Ways::new(&ground, here, me.dir);
    let aim = players.iter().filter_map(|&(p, _)| in_line(me.pos, p, SLACK).filter(|_| clear_shot(ter, me.pos, p)).map(|d| (d, p)));
    let aim = aim.min_by(|a, b| a.1.distance_squared(me.pos).total_cmp(&b.1.distance_squared(me.pos))).map(|a| a.0);
    let there = route.goal == Some(here) && (me.pos - centre(here)).abs().max_element() <= ON_CELL;
    let hurt = style.evade && route.stand >= 0.0 && route.hp.saturating_sub(me.hp) >= BOSS_EVADE_HITS;
    let lost = route.goal.and_then(|g| ground.index(g)).and_then(|i| ways.cost(i)).is_none();
    let settled = there && (aim.is_none() || route.stand <= 0.0);
    let gone = |g: Cell| !players.iter().any(|&(p, _)| in_line(centre(g), p, SLACK).is_some());
    let under_way = |route: &Route| route.keep < style.keep - STICK;
    let stale = route.stand >= 0.0 && under_way(route) && route.goal.is_some_and(gone);
    let fresh = route.keep <= 0.0 || hurt || lost || settled;
    if fresh || stale {
        route.goal = pick(route.picks, style, &ground, &ways, (here, hurt), ter, bottom, players, rng);
    }
    // Following a player who moved on is still the same move.
    if fresh {
        route.picks = route.picks.wrapping_add(1);
        (route.keep, route.stand) = if hurt { (EVADE, -1.0) } else { (style.keep, style.hold) };
        route.hp = me.hp;
    }
    let step = route.goal.and_then(|g| ground.index(g)).and_then(|i| ways.first(i));
    let off = centre(here) - me.pos;
    // On the spot it stands and aims; a look just short of it drives on to the cell's centre.
    let last = if there { None } else { Dir::from_vec(off, ON_CELL) };
    let Some((dir, run)) = step.or(last.filter(|_| route.goal == Some(here)).map(|d| (d, 0))) else {
        route.stand -= AIM_LOOK;
        return (None, aim.unwrap_or(me.dir), AIM_LOOK);
    };
    // Someone in its sights on the way: stop and shoot, or shoot on the move if it is driving at them anyway. Not
    // before it has left the last spot, or it would never leave.
    if let Some(face) = aim.filter(|&d| route.stand > 0.0 && d != dir && under_way(route)) {
        route.stand = (route.stand - AIM_LOOK).max(0.0);
        return (None, face, AIM_LOOK);
    }
    let along = off.dot(me.dir.vec());
    let (want, leg) = if dir.is_vertical() == me.dir.is_vertical() {
        (dir, off.dot(dir.vec()) + run as f32 * CELL)
    } else if along.abs() <= ON_CELL {
        (dir, run as f32 * CELL)
    } else {
        // Between two cells: on to the crossing first, a turn here would jump.
        (if along > 0.0 { me.dir } else { opposite(me.dir) }, along.abs())
    };
    route.leg = me.odometer + leg.max(0.5);
    (Some(want), want, LOOK)
}

/// The best spot for this boss's taste; lowest score wins, the first of equals. `hurt`: any spot out of the
/// players' lines instead of one in them.
fn pick(
    picks: u8,
    style: &BossStyle,
    ground: &Ground,
    ways: &Ways,
    (here, hurt): (Cell, bool),
    ter: &Terrain,
    bottom: f32,
    players: &[(Vec2, Dir)],
    rng: &mut Rng,
) -> Option<Cell> {
    let at = centre(here);
    let near = players.iter().map(|p| p.0).min_by(|a, b| a.distance_squared(at).total_cmp(&b.distance_squared(at)));
    let target = match players {
        [] => Vec2::new(FIELD / 2.0, bottom),
        all if style.switch => all[picks as usize % all.len()].0,
        _ => near.unwrap(),
    };
    let middle = Vec2::new(FIELD / 2.0, bottom + FIELD / 2.0);
    let mut best: Option<(f32, Cell)> = None;
    for i in 0..ground.cost.len() {
        let Some(cost) = ways.cost(i) else { continue };
        let c = ground.cell(i);
        let p = centre(c);
        let line = |to: Vec2| in_line(p, to, SLACK).filter(|_| clear_shot(ter, p, to));
        let mut score = cost as f32 * CELL / OPEN as f32 * style.travel
            + (p.distance(target) - style.range).abs()
            + p.distance(middle) * style.home
            + (p.y - at.y).abs() * style.lateral
            + rng.f32() * style.noise;
        if hurt {
            score += players.iter().filter(|&&(to, _)| line(to).is_some()).count() as f32 * 150.0;
        } else {
            score += if line(target).is_some() { 0.0 } else { 110.0 };
            // Down the barrel of a player who already faces that spot.
            score += players.iter().filter(|&&(to, facing)| line(to).is_some_and(|d| facing == opposite(d))).count() as f32 * style.flank;
        }
        // A new spot unless it is penned in: standing on in the old one made it an easy target.
        if c.0.abs_diff(here.0).max(c.1.abs_diff(here.1)) < HULL {
            score += 1000.0;
        }
        if best.is_none_or(|b| score < b.0) {
            best = Some((score, c));
        }
    }
    best.map(|b| b.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::boss_style;

    fn at(c: Cell) -> Vec2 {
        centre(c)
    }

    fn block(ter: &mut Terrain, x: usize, y: usize, w: usize, h: usize, tile: Tile) {
        for sy in y * 2..(y + h) * 2 {
            for sx in x * 2..(x + w) * 2 {
                ter.set(sx, sy, tile);
            }
        }
    }

    #[test]
    fn goes_round_brick_when_that_is_quick_and_crushes_it_when_it_is_not() {
        let mut ter = Terrain::default();
        block(&mut ter, 10, 10, 4, 2, Tile::Brick);
        let way = |ter: &Terrain, crush| {
            let g = Ground::new(ter, 0.0, &[], crush);
            Ways::new(&g, (10, 2), Dir::Up).cost(g.index((10, 16)).unwrap()).unwrap()
        };
        let straight = 14 * OPEN;
        assert!(way(&ter, 4) > straight, "crushing is slower than open ground");
        assert_eq!(way(&ter, 100), way(&ter, 1000), "round the block");
        block(&mut ter, 0, 10, 26, 2, Tile::Brick);
        assert!(way(&ter, 1000) > 5000, "a brick wall is crushed when there is no way round");
        block(&mut ter, 0, 10, 26, 2, Tile::Steel);
        let g = Ground::new(&ter, 0.0, &[], 4);
        assert_eq!(Ways::new(&g, (10, 2), Dir::Up).cost(g.index((10, 16)).unwrap()), None, "steel is never ground");
    }

    #[test]
    fn a_gap_narrower_than_the_hull_and_a_parked_tank_are_shut() {
        let mut ter = Terrain::default();
        block(&mut ter, 0, 10, 11, 2, Tile::Steel);
        block(&mut ter, 14, 10, 12, 2, Tile::Steel);
        assert!(!Ground::new(&ter, 0.0, &[], 6).open((11, 10)), "three cells");
        block(&mut ter, 14, 10, 1, 2, Tile::Empty);
        assert!(Ground::new(&ter, 0.0, &[], 6).open((11, 10)), "four");
        let sentry = Rect::from_center_size(at((11, 10)), Vec2::splat(16.0));
        let g = Ground::new(&ter, 0.0, &[sentry], 6);
        assert!(!g.open((11, 10)));
        assert!(g.room(at((11, 2))) < Ground::new(&ter, 0.0, &[], 6).room(at((11, 2))), "the sentry plugs the gap");
    }

    #[test]
    fn every_boss_takes_a_spot_it_can_shoot_from() {
        let ter = Terrain::default();
        let players = [(Vec2::new(40.0, 16.0), Dir::Up), (Vec2::new(168.0, 16.0), Dir::Left)];
        for d in 1..=crate::rules::CITY_DISTRICTS {
            let mut route = Route::default();
            let me = Hull { pos: at((11, 20)), dir: Dir::Down, blocked: false, odometer: 0.0, hp: 30 };
            for n in 0..6 {
                let style = boss_style(d, route.picks);
                route.keep = 0.0;
                decide(&mut route, &style, &me, &ter, 0.0, &players, &[], &mut Rng::new(n));
                let goal = at(route.goal.unwrap());
                assert!(players.iter().any(|p| in_line(goal, p.0, SLACK).is_some()), "district {d}: {goal}");
            }
        }
    }

    #[test]
    fn a_blocked_boss_turns_away_and_a_beaten_one_leaves_the_line() {
        let ter = Terrain::default();
        let players = [(Vec2::new(104.0, 16.0), Dir::Up)];
        let style = boss_style(2, 0);
        let mut route = Route { goal: Some((11, 6)), keep: 3.0, hp: 30, ..Route::default() };
        let mut me = Hull { pos: at((11, 12)), dir: Dir::Down, blocked: false, odometer: 0.0, hp: 30 };
        let order = |route: &mut Route, me: &Hull| decide(route, &style, me, &ter, 0.0, &players, &[], &mut Rng::new(1)).0;
        assert_eq!(order(&mut route, &me), Some(Dir::Down));
        me.blocked = true;
        assert_ne!(order(&mut route, &me), Some(Dir::Down));
        me.blocked = false;
        me.hp -= BOSS_EVADE_HITS;
        order(&mut route, &me);
        assert_eq!(in_line(at(route.goal.unwrap()), players[0].0, SLACK), None, "out of the player's line");
    }
}
