//! One fixed set of lanes from the first warning through the last shell.

use crate::geom::{Dir, FIELD};
use crate::rules::{BOSS_CHARGE, BOSS_ECHO, BossKit, Strike};
use bevy::math::Vec2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Beat {
    Cooldown,
    Charge,
    Echo,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Attack {
    pub beat: Beat,
    pub remaining: f32,
    pub index: u8,
    pub target: Option<Vec2>,
    /// Seconds to the next sentry call of a boss with a clock for them (`rules::sentry_wait`).
    pub sentry_in: f32,
}

impl Default for Attack {
    fn default() -> Self {
        Self { beat: Beat::Cooldown, remaining: 4.0, index: 0, target: None, sentry_in: 0.0 }
    }
}

/// A lane fires both ways for a boss barrage, only in the indicated direction for artillery.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Volley {
    pub center: Vec2,
    pub artillery: bool,
    row: Option<Dir>,
    column: Option<Dir>,
}

impl Volley {
    pub(super) fn aim(strike: Strike, boss: Vec2, target: Option<Vec2>) -> Self {
        use Dir::*;
        use Strike::*;
        let barrage =
            |row: bool, column: bool| Self { center: boss, artillery: false, row: row.then_some(Right), column: column.then_some(Down) };
        let edge = |center, row, column| Self { center, artillery: true, row, column };
        match (strike, target) {
            (Row, _) => barrage(true, false),
            (Column, _) => barrage(false, true),
            (Hunt, Some(p)) => {
                let delta = (p - boss).abs();
                let horizontal = delta.x > delta.y;
                barrage(horizontal, !horizontal)
            }
            (FromLeft, Some(p)) => edge(p, Some(Right), None),
            (FromTop, Some(p)) => edge(p, None, Some(Down)),
            (FromTopLeft, Some(p)) => edge(p, Some(Right), Some(Down)),
            (FromBottomRight, Some(p)) => edge(p, Some(Left), Some(Up)),
            // No eligible player at lock-on: warn and fire a normal cross.
            (Cross, _) | (_, None) => barrage(true, true),
        }
    }

    pub fn lanes(self) -> impl Iterator<Item = (Dir, f32)> {
        self.row.map(|d| (d, self.center.y)).into_iter().chain(self.column.map(|d| (d, self.center.x)))
    }

    pub fn shells(self, size: f32, bottom: f32) -> Vec<(Vec2, Dir)> {
        const OFFSETS: [f32; 3] = [-10.0, 0.0, 10.0];
        let mut shells = Vec::with_capacity(12);
        for (dir, at) in self.lanes() {
            let side = if dir.is_vertical() { Vec2::X } else { Vec2::Y };
            if self.artillery {
                let start = entry(dir, at, bottom) + dir.vec() * 6.0;
                shells.extend(OFFSETS.map(|off| (start + side * off, dir)));
            } else {
                for d in Dir::ALL.into_iter().filter(|d| d.is_vertical() == dir.is_vertical()) {
                    let start = self.center + d.vec() * (size / 2.0 - 2.0);
                    shells.extend(OFFSETS.map(|off| (start + side * off, d)));
                }
            }
        }
        shells
    }
}

/// Shared by the chevrons and the shells, including Overlord's reversed approach.
pub fn entry(dir: Dir, at: f32, bottom: f32) -> Vec2 {
    match dir {
        Dir::Right => Vec2::new(0., at),
        Dir::Left => Vec2::new(FIELD, at),
        Dir::Down => Vec2::new(at, bottom + FIELD),
        Dir::Up => Vec2::new(at, bottom),
    }
}

impl Attack {
    pub fn warning(self, kit: BossKit, boss: Vec2) -> Option<Volley> {
        (self.beat != Beat::Cooldown).then(|| Volley::aim(kit.cycle[self.index as usize % kit.cycle.len()], boss, self.target))
    }

    /// Rage can shorten a rest, never a warning or the delay before a promised echo.
    pub fn tick(&mut self, dt: f32, kit: BossKit, gap: f32, boss: Vec2, players: &[Vec2]) -> Option<Volley> {
        if self.beat == Beat::Cooldown {
            self.remaining = self.remaining.min(kit.rest(self.index as usize, gap));
        }
        self.remaining -= dt;
        if self.remaining > 0.0 {
            return None;
        }
        let Some(volley) = self.warning(kit, boss) else {
            self.target = players.iter().copied().min_by(|a, b| a.distance_squared(boss).total_cmp(&b.distance_squared(boss)));
            self.beat = Beat::Charge;
            self.remaining = BOSS_CHARGE;
            return None;
        };
        if self.beat == Beat::Charge && kit.echo && !volley.artillery {
            self.beat = Beat::Echo;
            self.remaining = BOSS_ECHO;
        } else {
            self.beat = Beat::Cooldown;
            self.target = None;
            self.index = ((self.index as usize + 1) % kit.cycle.len()) as u8;
            self.remaining = kit.rest(self.index as usize, gap);
        }
        Some(volley)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::boss::BAND;
    use crate::rules::{CITY_DISTRICTS, FAST_BULLET, boss_barrage_gap, boss_kit};

    const BOSS: Vec2 = Vec2::new(104., 500.);
    const PLAYER: Vec2 = Vec2::new(64., 432.);
    const BOTTOM: f32 = 384.;

    #[test]
    fn every_charge_fires_only_the_warned_lanes_and_only_red_lanes_echo() {
        for d in 1..=CITY_DISTRICTS {
            let kit = boss_kit(d);
            let gap = boss_barrage_gap(d, kit.rage);
            let mut a = Attack::default();
            for (i, &strike) in kit.cycle.iter().enumerate() {
                assert_eq!(a.index as usize, i);
                assert_eq!(a.warning(kit, BOSS), None);
                assert_eq!(a.tick(a.remaining, kit, gap, BOSS, &[PLAYER]), None);
                let v = a.warning(kit, BOSS).unwrap();
                let edge = strike.artillery();
                assert_eq!(v.artillery, edge);
                assert_eq!(v.center, if edge { PLAYER } else { BOSS });
                assert_eq!(a.remaining, BOSS_CHARGE);
                assert_eq!(a.tick(BOSS_CHARGE, kit, gap, BOSS, &[]), Some(v), "lock survives losing the target");
                if kit.echo && !edge {
                    assert_eq!(a.beat, Beat::Echo);
                    assert_eq!(a.warning(kit, BOSS), Some(v));
                    assert_eq!(a.tick(BOSS_ECHO, kit, gap, BOSS, &[]), Some(v));
                }
                assert_eq!(a.beat, Beat::Cooldown);
                assert_eq!(a.remaining, kit.rest(i + 1, gap));
                assert!(gap * FAST_BULLET * 0.75 > FIELD, "shells clear the arena before the next warning");

                let shells = v.shells(32., BOTTOM);
                assert_eq!(shells.len(), v.lanes().count() * if edge { 3 } else { 6 });
                for (p, d) in shells {
                    let (heading, at) = v.lanes().find(|(dir, _)| dir.is_vertical() == d.is_vertical()).unwrap();
                    let offset = if d.is_vertical() { p.x } else { p.y };
                    assert!((offset - at).abs() + 2.0 <= BAND / 2.);
                    if edge {
                        assert_eq!(d, heading);
                        assert_eq!((p - entry(d, at, BOTTOM)).dot(d.vec()), 6.);
                    } else {
                        assert_eq!((p - BOSS).dot(d.vec()), 14.);
                    }
                }
            }
            assert_eq!(a.index, 0);
        }
    }

    #[test]
    fn jackal_tracks_the_closer_axis_and_marks_break_ties_in_spawn_order() {
        let aim = |strike, pos| Volley::aim(strike, BOSS, Some(pos));
        assert_eq!(aim(Strike::Hunt, PLAYER), aim(Strike::Column, PLAYER));
        assert_eq!(aim(Strike::Hunt, Vec2::new(32., 510.)), aim(Strike::Row, PLAYER));
        let mut a = Attack::default();
        let kit = boss_kit(9);
        a.tick(4., kit, 5., BOSS, &[PLAYER, Vec2::new(144., PLAYER.y)]);
        let v = a.warning(kit, BOSS).unwrap();
        assert_eq!(v.center, PLAYER);
        assert_eq!(v.lanes().collect::<Vec<_>>(), [(Dir::Right, PLAYER.y), (Dir::Down, PLAYER.x)]);
        let reverse = aim(Strike::FromBottomRight, PLAYER);
        assert_eq!(reverse.lanes().collect::<Vec<_>>(), [(Dir::Left, PLAYER.y), (Dir::Up, PLAYER.x)]);
        assert_eq!(Volley::aim(Strike::FromTopLeft, BOSS, None), aim(Strike::Cross, PLAYER));
    }
}
