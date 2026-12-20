//! Signature attacks. Time is counted in 60 Hz steps so short pulses and shots cannot
//! disappear at low frame rates. The renderer and collision code read the same stage.
use super::*;
use crate::game::combat::Hit;
use crate::geom::SUB;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Part {
    pub pos: Vec2,
    pub hp: u8,
    pub fuse: u16,
}

#[derive(Debug, Default, PartialEq)]
pub struct Special {
    pub queued: bool,
    /// Zero between moves. Otherwise the last simulated frame plus one.
    pub tick: u16,
    pub carry: f32,
    pub dir: Dir,
    pub aim: Vec2,
    pub distance: f32,
    pub stopped: bool,
    pub parts: [Part; 6],
    pub plates: [u8; 3],
    pub turn: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Move {
    Slam,
    Hunters,
    Mortar,
    Rush,
    Guns,
    Plough,
    Rail,
    Trail,
    Towers,
    Crown,
}

use Move::*;

pub fn stage(d: usize, t: u16) -> Option<(Move, u16)> {
    Some(match d {
        1 if t < 192 => (Slam, t),
        2 if t < 226 => (Hunters, t),
        3 if t < 228 => (Mortar, t),
        4 if t < 468 => (Rush, t % 234),
        5 if t < 260 => (Guns, t),
        6 if t < 222 => (Plough, t),
        7 if t < 160 => (Rail, t),
        8 if t < 330 => (Trail, t),
        10 => match t {
            0..180 => (Towers, t),
            180..342 => (Rush, t - 180),
            342..462 => (Rail, t - 342),
            462..630 => (Guns, t - 462),
            630..794 => (Crown, t - 630),
            _ => return None,
        },
        _ => return None,
    })
}

pub const DROPS: [u16; 6] = [24, 48, 72, 96, 120, 156];

pub fn facing(v: Vec2) -> Dir {
    Dir::from_vec(v, 0.001).unwrap_or(Dir::Down)
}

pub fn side(dir: Dir) -> Vec2 {
    dir.vec().perp()
}

pub fn blade(pos: Vec2, dir: Dir) -> Rect {
    Rect::from_center_size(pos, if dir.is_vertical() { Vec2::new(52., 10.) } else { Vec2::new(10., 52.) })
}

pub type Shot = (Entity, Vec2, Dir, f32, bool);

pub(super) struct Arena<'a, 'w, 'f, 's> {
    pub owner: Entity,
    pub players: &'a [(Entity, Vec2, usize)],
    pub obstacles: &'a [Rect],
    pub view: &'a View,
    pub terrain: &'a mut Terrain,
    pub shots: &'a mut Vec<Shot>,
    pub hits: &'a mut MessageWriter<'w, Hit>,
    pub fx: &'a mut MessageWriter<'f, Fx>,
    pub sfx: &'a mut MessageWriter<'s, Sfx>,
}

impl Arena<'_, '_, '_, '_> {
    fn nearest(&self, p: Vec2) -> Option<(Entity, Vec2, usize)> {
        self.players.iter().copied().min_by(|a, b| a.1.distance_squared(p).total_cmp(&b.1.distance_squared(p)))
    }

    fn damage(&mut self, area: Rect) -> bool {
        let mut hit = false;
        for &(target, p, _) in self.players {
            if overlaps(area, rect_at(p, 16.)) {
                self.hits.write(Hit { target, by: Team::Enemy, shooter: self.owner });
                hit = true;
            }
        }
        hit
    }

    fn open(&self, r: Rect) -> bool {
        r.min.y >= self.view.bottom && r.max.y <= self.view.top() && !self.terrain.blocks_tank(r)
    }

    fn placement(&self, preferred: Vec2, boss: Vec2, other: Option<Vec2>) -> Option<Vec2> {
        super::sentry_spots(self.view.bottom, |p| self.open(rect_at(p, 16.)) && !overlaps(rect_at(p, 16.), rect_at(boss, 32.)), &[])
            .into_iter()
            .filter(|&p| !self.obstacles.iter().any(|&r| overlaps(r, rect_at(p, 16.))))
            .filter(|&p| other.is_none_or(|at| !overlaps(rect_at(p, 16.), rect_at(at, 16.))))
            .filter(|&p| !self.players.iter().any(|&(_, at, _)| overlaps(rect_at(p, 20.), rect_at(at, 16.))))
            .min_by(|a, b| a.distance_squared(preferred).total_cmp(&b.distance_squared(preferred)))
    }

    fn blast(&mut self, p: Vec2, diameter: f32) {
        self.damage(rect_at(p, diameter));
        self.fx.write(Fx { kind: FxKind::TankBoom, pos: p });
        self.sfx.write(Sfx::EnemyBoom);
    }

    fn shoot(&mut self, p: Vec2, dir: Dir, speed: f32, heavy: bool) {
        self.shots.push((self.owner, p, dir, speed, heavy));
    }

    // Sweep in short steps. A crush can remove brick, never steel, water or a gate.
    fn advance(&mut self, p: &mut Vec2, dir: Dir, amount: f32, crush: bool, ram: bool) -> bool {
        let mut remaining = amount;
        while remaining > 0. {
            let step = remaining.min(1.);
            let next = *p + dir.vec() * step;
            let area = rect_at(next, 32.);
            if area.min.y < self.view.bottom
                || area.max.y > self.view.top()
                || (self.terrain.blocks_tank(area) && !(crush && self.terrain.only(area, Tile::Brick)))
                || self.obstacles.iter().any(|&r| overlaps(area, r))
            {
                return false;
            }
            let contact = if ram { self.damage(area) } else { self.players.iter().any(|&(_, at, _)| overlaps(area, rect_at(at, 16.))) };
            if contact {
                return false;
            }
            if crush {
                self.terrain.replace_in(area, Tile::Brick, Tile::Empty)
            }
            *p = next;
            remaining -= step;
        }
        true
    }
}

impl Special {
    pub fn new() -> Self {
        Self { dir: Dir::Down, plates: [5, 2, 2], ..default() }
    }

    pub fn current(&self, d: usize) -> Option<(Move, u16)> {
        stage(d, self.tick.checked_sub(1)?)
    }

    pub fn rotate(&mut self, dt: f32) {
        self.turn += dt;
        if self.turn >= 3. {
            self.turn -= 3.;
            self.dir = facing(-side(self.dir));
        }
    }

    /// Return true when a projectile is absorbed before reaching the hull.
    pub fn intercept(&mut self, d: usize, p: Vec2, shot: Rect, dir: Dir) -> bool {
        if d == 9 {
            for (i, v) in [self.dir.vec(), side(self.dir), -side(self.dir)].into_iter().enumerate() {
                if self.plates[i] > 0 && v == -dir.vec() && overlaps(shot, rect_at(p, 32.)) {
                    self.plates[i] -= 1;
                    return true;
                }
            }
        }
        let Some((kind, t)) = self.current(d) else { return false };
        for (i, a) in self.parts.iter_mut().enumerate() {
            if a.hp == 0 {
                continue;
            }
            let area = match kind {
                Hunters | Towers => rect_at(a.pos, 16.),
                Trail => rect_at(a.pos, 12.),
                Plough => blade(a.pos, self.dir),
                Guns if t < 168 && i < 2 => rect_at(a.pos, 10.),
                _ => continue,
            };
            if overlaps(shot, area) {
                a.hp -= 1;
                return true;
            }
        }
        false
    }

    pub(super) fn run(&mut self, dt: f32, d: usize, p: &mut Vec2, tank: &mut Tank, a: &mut Arena) -> bool {
        self.carry += dt * 60.;
        while self.carry >= 1. {
            self.carry -= 1.;
            let Some((kind, t)) = stage(d, self.tick) else {
                *self = Self::new();
                return true;
            };
            if t == 0 {
                self.parts = default();
                self.stopped = false;
                self.distance = 0.;
                self.dir = facing(a.nearest(*p).map_or(tank.dir.vec(), |u| u.1 - *p));
                a.sfx.write(Sfx::BossCharge);
            }
            let before = *p;
            self.frame(kind, t, p, a);
            tank.dir = self.dir;
            tank.odometer += before.distance(*p);
            self.tick += 1;
        }
        false
    }

    fn frame(&mut self, kind: Move, t: u16, p: &mut Vec2, a: &mut Arena) {
        let target = a.nearest(*p).map_or(*p + self.dir.vec() * 48., |u| u.1);
        let forward = self.dir.vec();
        let across = side(self.dir);
        match kind {
            Slam if (72..=102).contains(&t) => {
                let area = rect_at(*p, 32. + (t - 72) as f32 * 3.2);
                a.terrain.replace_in(area, Tile::Brick, Tile::Empty);
                a.damage(area);
                if t == 72 {
                    a.fx.write(Fx { kind: FxKind::Bricks, pos: *p });
                    a.sfx.write(Sfx::EnemyBoom);
                }
            }
            Hunters | Towers => {
                if t == 0 {
                    self.aim = target;
                    for (i, offset) in [-1., 1.].into_iter().enumerate() {
                        let preferred = *p + (forward + across * offset) * if kind == Towers { 44. } else { 24. };
                        let other = (self.parts[0].hp > 0).then_some(self.parts[0].pos);
                        if let Some(at) = a.placement(preferred, *p, other) {
                            self.parts[i] = Part { pos: at, hp: if kind == Hunters { 1 } else { 2 }, fuse: 0 }
                        }
                    }
                }
                for (i, unit) in self.parts[..2].iter_mut().enumerate() {
                    if unit.hp == 0 {
                        continue;
                    }
                    if kind == Towers {
                        if t == 72 {
                            let dir = if i == 0 { Dir::Down } else { Dir::Right };
                            let at = if i == 0 { self.aim.x } else { self.aim.y };
                            for offset in [-10., 0., 10.] {
                                a.shoot(entry(dir, at, a.view.bottom) + dir.vec() * 6. + side(dir) * offset, dir, 180., false)
                            }
                            a.sfx.write(Sfx::Shoot);
                            unit.hp = 0
                        }
                        continue;
                    }
                    if t >= 36 && unit.fuse == 0 {
                        let delta = a.nearest(unit.pos).map_or(target, |u| u.1) - unit.pos;
                        let first = facing(delta);
                        for step in [first.vec(), side(first) * delta.dot(side(first)).signum()] {
                            let next = unit.pos + step * 0.65;
                            if a.open(rect_at(next, 12.)) && !overlaps(rect_at(next, 12.), rect_at(*p, 32.)) {
                                unit.pos = next;
                                break;
                            }
                        }
                        if delta.length() < 25. || t >= 160 {
                            unit.fuse = t + 48
                        }
                    }
                    if t == unit.fuse && unit.fuse > 0 {
                        unit.hp = 0;
                        a.blast(unit.pos, 44.);
                        if overlaps(rect_at(*p, 32.), rect_at(unit.pos, 44.))
                            && let Some((shooter, _, slot)) = a.nearest(unit.pos)
                        {
                            a.hits.write(Hit { target: a.owner, by: Team::Player(slot), shooter });
                        }
                    }
                }
            }
            Mortar => {
                for (i, begin) in [0, 78].into_iter().enumerate() {
                    let round = &mut self.parts[i];
                    if t == begin {
                        round.pos = target
                    }
                    if t == begin + 36 {
                        a.fx.write(Fx { kind: FxKind::Muzzle(self.dir), pos: *p + forward * 16. });
                        a.sfx.write(Sfx::Shoot);
                    }
                    if t == begin + 90 {
                        a.blast(round.pos, 32.);
                        a.terrain.replace_in(rect_at(round.pos, 32.), Tile::Brick, Tile::Empty)
                    }
                }
            }
            Rush => {
                if t < 72 {
                    tank_rev(a, *p, self.dir, t)
                }
                if (72..114).contains(&t) && !self.stopped {
                    let next = (t - 71) as f32 * 96. / 42.;
                    self.stopped = !a.advance(p, self.dir, next - self.distance, true, true);
                    self.distance = next;
                    if self.stopped {
                        a.fx.write(Fx { kind: FxKind::Sparks, pos: *p + forward * 16. });
                        a.sfx.write(Sfx::Steel);
                    }
                }
            }
            Guns => {
                if t == 0 {
                    for (i, x) in [-14., 14.].into_iter().enumerate() {
                        self.parts[i] = Part { pos: *p + forward * 14. + across * x, hp: 3, fuse: 0 }
                    }
                }
                let right = t >= 84;
                let gun = self.parts[right as usize];
                if gun.hp > 0 && matches!(t, 53 | 62 | 71 | 137) {
                    a.shoot(gun.pos, self.dir, if right { 110. } else { 155. }, right);
                    a.sfx.write(Sfx::Shoot);
                }
            }
            Plough => {
                if t == 0 {
                    self.parts[0] = Part { pos: *p + forward * 20., hp: 2, fuse: 0 }
                }
                let part = &mut self.parts[0];
                if (66..138).contains(&t) && !self.stopped {
                    self.stopped = !a.advance(p, self.dir, 2. / 3., true, true);
                    if !self.stopped {
                        let strip = Rect::from_center_size(*p - forward * 18., across.abs() * 32. + forward.abs() * 4.);
                        a.terrain.replace_in(strip, Tile::Empty, Tile::Ice)
                    }
                    part.pos = *p + forward * 20.
                }
                if part.hp > 0 && t >= 66 {
                    if t >= 138 {
                        part.pos += forward * 1.65
                    }
                    let area = blade(part.pos, self.dir);
                    if area.min.y < a.view.bottom || area.max.y > a.view.top() || !a.terrain.only(area, Tile::Brick) {
                        part.hp = 0;
                    } else {
                        a.terrain.replace_in(area, Tile::Brick, Tile::Empty);
                        a.damage(area);
                    }
                }
            }
            Rail => {
                if t <= 54 {
                    self.aim = (target - *p).try_normalize().unwrap_or(forward);
                    self.dir = facing(self.aim);
                }
                if t <= 93 {
                    let start = *p + self.aim * 16.;
                    self.distance = rail_length(a.terrain, a.view, start, self.aim);
                    if t == 93 {
                        for i in 0..(self.distance * 2.) as usize {
                            let q = start + self.aim * (i as f32 * 0.5);
                            if a.terrain.at(q.x, q.y) == Tile::Brick {
                                a.terrain.set((q.x / SUB) as usize, (q.y / SUB) as usize, Tile::Empty)
                            }
                        }
                        for &(entity, pos, _) in a.players {
                            if rail_hit(start, self.aim, self.distance, pos) {
                                a.hits.write(Hit { target: entity, by: Team::Enemy, shooter: a.owner });
                            }
                        }
                        a.fx.write(Fx { kind: FxKind::Sparks, pos: start + self.aim * self.distance });
                        a.sfx.write(Sfx::Shoot);
                    }
                }
            }
            Trail => {
                if t == 0 || t == 120 {
                    // Pick the longest open lane, then turn across it towards the player.
                    let options = if t == 0 {
                        [Dir::Right, Dir::Left, Dir::Up, Dir::Down].as_slice()
                    } else if self.dir.is_vertical() {
                        [Dir::Right, Dir::Left].as_slice()
                    } else {
                        [Dir::Up, Dir::Down].as_slice()
                    };
                    self.dir = *options
                        .iter()
                        .max_by_key(|d| {
                            let room = (1..=32).take_while(|i| a.open(rect_at(*p + d.vec() * (*i as f32 * 4.), 32.))).count();
                            (room, ((target - *p).dot(d.vec()) * 10.) as i32)
                        })
                        .unwrap();
                }
                if (24..156).contains(&t) {
                    a.advance(p, self.dir, 4. / 3., false, false);
                }
                for (i, drop) in DROPS.into_iter().enumerate() {
                    let pool = &mut self.parts[i];
                    if t == drop {
                        *pool = Part { pos: *p, hp: 1, fuse: 0 }
                    }
                    if t == drop + 174 {
                        pool.hp = 0
                    }
                    if pool.hp > 0 && t >= drop + 48 {
                        a.damage(rect_at(pool.pos, 36.));
                    }
                }
            }
            Crown if t == 72 || t == 102 => {
                let volley = attack::Volley::aim(rules::Strike::Cross, *p, None);
                for (pos, dir) in volley.shells(32., a.view.bottom) {
                    a.shoot(pos, dir, 180., false)
                }
                a.sfx.write(Sfx::Shoot);
            }
            _ => (),
        }
    }
}

fn tank_rev(a: &mut Arena, p: Vec2, dir: Dir, t: u16) {
    if t.is_multiple_of(8) {
        for x in [-10., 10.] {
            a.fx.write(Fx { pos: p - dir.vec() * 16. + side(dir) * x, kind: FxKind::Sparks });
        }
    }
}

fn rail_length(terrain: &Terrain, view: &View, start: Vec2, dir: Vec2) -> f32 {
    for i in 0..600 {
        let q = start + dir * (i as f32 * 0.5);
        let tile = terrain.at(q.x, q.y);
        if q.x < 0. || q.x >= FIELD || q.y < view.bottom || q.y >= view.top() || tile.blocks_bullet() && tile != Tile::Brick {
            return i as f32 * 0.5;
        }
    }
    300.
}

fn rail_hit(start: Vec2, dir: Vec2, len: f32, p: Vec2) -> bool {
    (0..(len * 2.) as usize).any(|i| {
        let delta = (start + dir * (i as f32 * 0.5) - p).abs() - Vec2::splat(8.);
        delta.max(Vec2::ZERO).length_squared() < 16.
    })
}
