//! City Run district bosses. A charge locks one attack until its last volley.
//! Sentries arrive after a boss barrage and fall with the boss.

mod attack;
pub mod drive;
pub mod special;
pub use attack::{Attack, Beat, entry};

use super::city::{CityRun, Reach};
use super::stage::spawn_enemy;
use super::*;
use crate::geom::{FIELD, overlaps, rect_at};
use crate::rng::Rng;
use crate::rules::{self, Rank};
use crate::terrain::{Terrain, Tile};
use bevy::math::Rect;

pub const BAND: f32 = 24.0;
/// A sentry lands at least this far from every tank.
const SENTRY_ROOM: f32 = 24.0;
/// Random spots tried per sentry before the boss does without.
const SENTRY_TRIES: usize = 8;

/// Sentry spots in the view starting at `bottom`, in a fixed order (LAN: both machines pick the same one): cell
/// centres where `open` holds and no tank in `tanks` is within `SENTRY_ROOM`.
pub fn sentry_spots(bottom: f32, open: impl Fn(Vec2) -> bool, tanks: &[Rect]) -> Vec<Vec2> {
    let y0 = (bottom / 8.0).ceil() * 8.0 + 16.0;
    (0..((FIELD - 32.0) / 8.0) as usize)
        .flat_map(|row| (1..FIELD as usize / 8).map(move |col| Vec2::new(col as f32 * 8.0, y0 + row as f32 * 8.0)))
        .filter(|&p| {
            let room = rect_at(p, 16.0 + 2.0 * SENTRY_ROOM);
            open(p) && !tanks.iter().any(|&t| overlaps(room, t))
        })
        .collect()
}

/// Sub-cells of the brick ring a fortifying boss at `pos` raises: 8 units thick, one cell out from a 32-wide boss,
/// so it can still shuffle inside and shoot its way out (as can players).
pub fn ring(pos: Vec2) -> Vec<(usize, usize)> {
    let lo = |v: f32| ((v - 32.0) / 4.0).floor().max(0.0) as usize;
    (lo(pos.y)..lo(pos.y) + 16)
        .flat_map(|y| (lo(pos.x)..lo(pos.x) + 16).map(move |x| (x, y)))
        .filter(|&(x, y)| {
            let d = (x as f32 * 4.0 + 2.0 - pos.x).abs().max((y as f32 * 4.0 + 2.0 - pos.y).abs());
            (24.0..32.0).contains(&d)
        })
        .collect()
}

pub fn act(
    mut commands: Commands,
    time: Res<Time>,
    run: Res<StageRun>,
    session: Res<Session>,
    view: Res<View>,
    city: Option<Res<CityRun>>,
    reach: Option<Res<Reach>>,
    mut terrain: ResMut<Terrain>,
    mut rng: ResMut<Rng>,
    mut tanks: Query<(Entity, &mut Transform, &mut Tank, Option<&mut Gun>, Option<&mut Enemy>, Has<Spawning>)>,
    mut fx: MessageWriter<Fx>,
    mut sfx: MessageWriter<Sfx>,
    ids: Ids,
    mut hits: MessageWriter<combat::Hit>,
) {
    let (Some(city), Some(reach)) = (city, reach) else { return };
    let dt = time.delta_secs().min(0.05);
    // Read once before ticking anything so sentries also hold fire on the first and last warning ticks.
    let attack = city.boss.and_then(|b| tanks.get(b).ok()?.4.map(|ai| ai.attack));
    let resting = attack.is_some_and(|a| a.beat == Beat::Cooldown && a.remaining > dt);
    let rects: Vec<Rect> = tanks.iter().map(|(_, tf, t, ..)| rect_at(tf.translation.xy(), t.size)).collect();
    let sentries = tanks.iter().filter(|(.., e, _)| e.as_ref().is_some_and(|e| e.rank == Rank::Sentry)).count();
    // Spawn order: a tie for the nearest player goes the same way on every machine.
    let targets: Vec<_> = tanks
        .iter()
        .sort_by_key::<Entity, _>(|e| order(&ids, *e))
        .filter(|(_, _, _, _, _, spawning)| !spawning)
        .filter_map(|(e, tf, tank, ..)| match tank.team {
            Team::Player(i) => Some((e, tf.translation.xy(), i)),
            _ => None,
        })
        .collect();
    let players: Vec<_> = targets.iter().map(|t| t.1).collect();
    let obstacles: Vec<_> = tanks
        .iter()
        .filter(|(e, _, t, ..)| Some(*e) != city.boss && !matches!(t.team, Team::Player(_)))
        .map(|(_, tf, t, ..)| rect_at(tf.translation.xy(), t.size))
        .collect();
    let kit = rules::boss_kit(session.stage);
    let mut shells: Vec<special::Shot> = Vec::new();
    let mut call = 0;
    let mut fortify = None;
    // Spawn order: each sentry draws its next fire gap from the shared dice.
    for (e, mut tf, mut tank, gun, enemy, spawning) in tanks.iter_mut().sort_by_key::<Entity, _>(|e| order(&ids, *e)) {
        let (Some(mut gun), Some(mut ai)) = (gun, enemy) else { continue };
        let pos = tf.translation.xy();
        match ai.rank {
            Rank::Sentry if attack.is_none() => {
                commands.entity(e).try_despawn();
                fx.write(Fx { kind: FxKind::TankBoom, pos });
            }
            _ if spawning || run.freeze > 0.0 || run.phase != Phase::Play => {}
            Rank::Sentry if resting => {
                ai.fire_in -= dt;
                if ai.fire_in <= 0.0 {
                    let (lo, hi) = ai.rank.fire_gap(session.stage);
                    ai.fire_in = rng.range(lo, hi);
                    shells.extend(Dir::ALL.map(|d| (e, pos + d.vec() * 6.0, d, gun.stats.bullet_speed, false)));
                    // A quarter turn per volley: it reads as a spinning gun.
                    tank.dir = Dir::ALL[(Dir::ALL.iter().position(|&d| d == tank.dir).unwrap_or(0) + 1) % 4];
                }
            }
            Rank::Boss => {
                // Each HP phase acts once.
                while ai.phase < rules::boss_phase(ai.hp, ai.max_hp) {
                    // Don't wall off a dodge after the player has seen the warning.
                    if ai.phase == 1 && kit.fortify && !resting {
                        break;
                    }
                    ai.phase += 1;
                    sfx.write(match ai.phase {
                        1 => Sfx::BossPhase1,
                        2 => Sfx::BossPhase2,
                        _ => Sfx::BossPhase3,
                    });
                    match ai.phase {
                        2 if kit.fortify => fortify = Some(pos),
                        3 if kit.rage => tank.speed *= rules::RAGE_SPEED,
                        _ => {}
                    }
                }
                let gap = rules::boss_barrage_gap(session.stage, kit.rage && ai.phase >= 3);
                if session.stage == 9
                    && let Some(s) = ai.special.as_mut()
                {
                    s.rotate(dt)
                }
                // A completed volley schedules a signature move after the ordinary gun window.
                // Freeze the barrage clock until the entire move, including recovery, finishes.
                if ai.special.as_ref().is_some_and(|s| s.queued) {
                    ai.attack.remaining = (ai.attack.remaining.min(gap) - dt).max(0.);
                    if ai.attack.remaining > 0. {
                        continue;
                    }
                    tank.want = None;
                    tank.slide = 0.;
                    gun.trigger = false;
                    let mut current = pos;
                    let done = ai.special.as_mut().unwrap().run(
                        dt,
                        session.stage,
                        &mut current,
                        &mut tank,
                        &mut special::Arena {
                            owner: e,
                            players: &targets,
                            obstacles: &obstacles,
                            view: &view,
                            terrain: &mut terrain,
                            shots: &mut shells,
                            hits: &mut hits,
                            fx: &mut fx,
                            sfx: &mut sfx,
                        },
                    );
                    tf.translation.x = current.x;
                    tf.translation.y = current.y;
                    if done {
                        ai.attack.remaining = 4.0_f32.min(gap);
                        ai.fire_in = ai.fire_in.max(rules::AIM_TIME);
                        ai.turn_in = 0.;
                    }
                    continue;
                }
                // Runs from the start of the fight; until 2/3 HP a call brings nothing.
                if let Some(wait) = rules::sentry_wait(session.stage, gap) {
                    ai.attack.sentry_in = ai.attack.sentry_in.min(wait) - dt;
                    if ai.attack.sentry_in <= 0.0 && resting {
                        ai.attack.sentry_in = wait;
                        if ai.phase >= 1 {
                            call = rules::sentry_cap(session.stage).saturating_sub(sentries);
                        }
                    }
                }
                let fired = ai.attack.tick(dt, kit, gap, pos, &players);
                if attack.is_some_and(|a| a.beat == Beat::Cooldown) && ai.attack.beat == Beat::Charge {
                    sfx.write(Sfx::BossCharge);
                }
                if !resting {
                    // Keep the lanes fixed even on ice, including the final firing tick.
                    tank.want = None;
                    tank.slide = 0.0;
                    gun.trigger = false;
                }
                if let Some(volley) = fired {
                    let speed = gun.stats.bullet_speed * 0.75;
                    shells.extend(volley.shells(tank.size, view.bottom).into_iter().map(|(p, d)| (e, p, d, speed, false)));
                    if ai.attack.beat == Beat::Cooldown
                        && session.stage != 9
                        && let Some(s) = ai.special.as_mut()
                    {
                        s.queued = true;
                    }
                    sfx.write(Sfx::Barrage);
                    let own_clock = rules::sentry_wait(session.stage, gap).is_some();
                    if ai.phase >= 1 && !own_clock && !volley.artillery && ai.attack.beat == Beat::Cooldown {
                        call = rules::sentry_cap(session.stage).saturating_sub(sentries);
                    }
                }
            }
            _ => {}
        }
    }
    for (owner, pos, dir, speed, heavy) in shells {
        commands.spawn((
            Bullet { owner, heavy, team: Team::Enemy, dir, speed, power: false, trees: false },
            Transform::from_translation(pos.extend(0.0)),
            DespawnOnExit(Screen::Stage),
        ));
        fx.write(Fx { kind: FxKind::Muzzle(dir), pos: pos + dir.vec() * 2.0 });
    }
    if let Some(pos) = fortify {
        let rows = terrain.rows();
        for (x, y) in ring(pos) {
            let cell = Rect::new(x as f32 * 4.0, y as f32 * 4.0, x as f32 * 4.0 + 4.0, y as f32 * 4.0 + 4.0);
            let free = x < crate::geom::SUBS && y < rows && terrain.get(x, y) == Tile::Empty;
            if free && !rects.iter().any(|&t| overlaps(cell, t)) {
                terrain.set(x, y, Tile::Brick);
            }
        }
        fx.write(Fx { kind: FxKind::Bricks, pos });
        sfx.write(Sfx::Brick);
    }
    if call == 0 {
        return;
    }
    let mut taken = rects;
    let mut guns = obstacles;
    let at = city.boss.and_then(|b| tanks.get(b).ok()).map_or(Vec2::ZERO, |t| t.1.translation.xy());
    let room = |guns: &[Rect]| drive::Ground::new(&terrain, view.bottom, guns, 1).room(at);
    for _ in 0..call {
        let mut spots = sentry_spots(view.bottom, |p| reach.ok(p) && !terrain.blocks_tank(rect_at(p, 16.0)), &taken);
        let before = room(&guns);
        // Never where it would pen the boss in: sentries don't move.
        for _ in 0..SENTRY_TRIES.min(spots.len()) {
            let p = spots.swap_remove(rng.below(spots.len() as u32) as usize);
            guns.push(rect_at(p, 16.0));
            if room(&guns) * 4 < before * 3 {
                guns.pop();
                continue;
            }
            spawn_enemy(&mut commands, EnemyKind::Basic, Rank::Sentry, p, false, (session.stage, 1), &mut rng);
            taken.push(rect_at(p, 16.0));
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ring_leaves_the_boss_room_and_is_one_cell_thick() {
        let pos = Vec2::new(104.0, 500.0);
        let cells = ring(pos);
        assert_eq!(cells.len(), 16 * 16 - 12 * 12, "a full square band two sub-cells wide");
        for (x, y) in cells {
            let c = rect_at(Vec2::new(x as f32 * 4.0 + 2.0, y as f32 * 4.0 + 2.0), 4.0);
            assert!(!overlaps(c, rect_at(pos, 32.0 + 16.0)), "a cell of room left round the boss");
            assert!(overlaps(c, rect_at(pos, 64.0)));
        }
    }

    #[test]
    fn sentries_land_in_view_clear_of_tanks() {
        let player = rect_at(Vec2::new(104.0, 120.0), 16.0);
        let spots = sentry_spots(100.0, |_| true, &[player]);
        assert!(!spots.is_empty());
        for p in &spots {
            assert!(p.y - 8.0 >= 100.0 && p.y + 8.0 <= 100.0 + FIELD && p.x >= 8.0 && p.x <= FIELD - 8.0, "{p}");
            assert!(p.distance(Vec2::new(104.0, 120.0)) >= 16.0 + SENTRY_ROOM, "{p} too close");
        }
        assert!(sentry_spots(100.0, |_| false, &[]).is_empty(), "never on blocked ground");
    }
}
