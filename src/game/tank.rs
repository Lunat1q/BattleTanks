//! Player control, tank movement with collisions, and firing.

use super::*;
use crate::geom::{TILE, overlaps, rect_at, snap};
use crate::terrain::{Terrain, Tile};
use bevy::math::Rect;

const AUTOFIRE_DELAY: f32 = 0.25;

pub fn player_control(
    session: Res<Session>,
    devices: Res<DeviceIntents>,
    run: Res<StageRun>,
    mut tanks: Query<(&mut Tank, &mut Gun, Has<Paralyzed>, Has<Spawning>)>,
) {
    for (mut tank, mut gun, paralyzed, spawning) in &mut tanks {
        let Team::Player(i) = tank.team else { continue };
        // VERSUS: the other player's clock holds this one still too.
        let held = run.phase == Phase::Lost || paralyzed || spawning || run.frozen[i] > 0.0;
        let intent = if held { Intent::default() } else { session.intent(i, &devices) };
        tank.want = intent.dir;
        tank.assist = intent.assist;
        gun.trigger = intent.fire_pressed || (intent.fire && gun.cooldown <= 0.0);
    }
}

/// Move from `pos` up to `dist` along `dir`, stopping flush against whatever `blocked` reports.
pub fn advance(pos: Vec2, dir: Dir, dist: f32, blocked: impl Fn(Vec2) -> bool) -> Vec2 {
    let at = |d: f32| pos + dir.vec() * d;
    if !blocked(at(dist)) {
        return at(dist);
    }
    let (mut lo, mut hi) = (0.0, dist);
    for _ in 0..10 {
        let mid = (lo + hi) * 0.5;
        if blocked(at(mid)) { hi = mid } else { lo = mid }
    }
    at(lo)
}

/// Touch help: a tank stopped by a wall edge, with an opening up to `rules::CORNER_SLIDE` to one side, slides
/// towards it (at most `dist`), so a thumb that turned a little early or late still finds the gap. The nearer
/// opening wins, then left / down.
pub fn corner_slide(pos: Vec2, dir: Dir, dist: f32, blocked: impl Fn(Vec2) -> bool) -> Option<Vec2> {
    let side = if dir.is_vertical() { Vec2::X } else { Vec2::Y };
    (1..=rules::CORNER_SLIDE as i32).flat_map(|k| [-1.0, 1.0].map(|s| (k, s))).find_map(|(k, s)| {
        let way_free = (1..=k).all(|j| !blocked(pos + side * s * j as f32));
        (way_free && !blocked(pos + side * s * k as f32 + dir.vec())).then(|| pos + side * s * dist.min(k as f32))
    })
}

/// The nearest shell (position, heading) flying at a tank at `pos` from within `range`, its line through the tank's
/// body: the way to face it and how far its line runs beside the tank's centre.
pub fn incoming(pos: Vec2, size: f32, shells: &[(Vec2, Dir)], range: f32) -> Option<(Dir, f32)> {
    shells
        .iter()
        .filter_map(|&(b, d)| {
            let along = (pos - b).dot(d.vec());
            let beside = if d.is_vertical() { b.x - pos.x } else { b.y - pos.y };
            (along > 0.0 && along < range && beside.abs() < size / 2.0 + 2.0).then_some((along, d, beside))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, d, beside)| (Dir::ALL.into_iter().find(|f| f.vec() == -d.vec()).unwrap_or(d), beside))
}

/// The view's edges stop a tank leaving it, but one the scrolling view left half outside may still move along or
/// back in; blocking it outright froze it in place, spinning on every blocked turn until culled.
pub fn leaves_view(r: Rect, now: Rect, bottom: f32, top: f32) -> bool {
    r.min.y < bottom.min(now.min.y) || r.max.y > top.max(now.max.y)
}

pub fn drive(
    time: Res<Time>,
    session: Res<Session>,
    mut terrain: ResMut<Terrain>,
    view: Res<View>,
    bases: Query<&Transform, (With<Base>, Without<Tank>)>,
    mut tanks: Query<(Entity, &mut Tank, &mut Transform, Has<Spawning>, Option<&Enemy>)>,
    ids: Ids,
    mut fx: MessageWriter<Fx>,
    mut sfx: MessageWriter<Sfx>,
) {
    let dt = time.delta_secs().min(0.05);
    let mut rects: Vec<(Entity, Rect)> = tanks.iter().map(|(e, t, tf, ..)| (e, rect_at(tf.translation.xy(), t.size))).collect();
    let bases: Vec<Rect> = bases.iter().map(|tf| rect_at(tf.translation.xy(), TILE)).collect();

    // Spawn order: a tank that moves first takes the spot the next one wanted.
    for (e, mut tank, mut tf, spawning, enemy) in tanks.iter_mut().sort_by_key::<Entity, _>(|e| order(&ids, *e)) {
        if spawning {
            continue;
        }
        let mut pos = tf.translation.xy();
        let size = tank.size;
        let swimmer = matches!(tank.team, Team::Player(p) if session.slots[p].as_ref().is_some_and(|s| s.level >= rules::SWIM_LEVEL));
        // A district boss drives through brick: its shells cut a lane half as wide as its hull, so it never dug itself out.
        let crusher = enemy.is_some_and(|e| e.rank == Rank::Boss);
        let others: Vec<Rect> = rects
            .iter()
            .filter(|(o, r)| *o != e && !overlaps(*r, rect_at(pos, size))) // already overlapping: let them separate
            .map(|(_, r)| *r)
            .chain(bases.iter().copied())
            .collect();
        let now = rect_at(pos, size);
        let blocked = |p: Vec2| {
            let r = rect_at(p, size);
            let shut = terrain.blocks(r, swimmer) && !(crusher && terrain.only(r, Tile::Brick));
            shut || leaves_view(r, now, view.bottom, view.top()) || others.iter().any(|o| overlaps(*o, r))
        };

        let on_ice = terrain.at(pos.x, pos.y) == Tile::Ice;
        let go = match tank.want {
            Some(want) => {
                if want.is_vertical() != tank.dir.is_vertical() {
                    // Classic feel: turning snaps the old axis to the 8-unit grid so tanks fit gaps.
                    let snapped = if tank.dir.is_vertical() { Vec2::new(pos.x, snap(pos.y)) } else { Vec2::new(snap(pos.x), pos.y) };
                    if !blocked(snapped) {
                        pos = snapped;
                    }
                }
                tank.dir = want;
                tank.slide = if on_ice { rules::SLIDE_TIME } else { 0.0 };
                true
            }
            None if tank.slide > 0.0 => {
                tank.slide -= dt;
                true
            }
            None => false,
        };
        tank.moving = go;
        let crushing = |at: Vec2| crusher && terrain.blocks_tank(rect_at(at, size));
        let slow = if crushing(pos + tank.dir.vec() * 2.0) { rules::CRUSH_SPEED } else { 1.0 };
        let dist = if go { tank.speed * slow * dt } else { 0.0 };
        let mut new = advance(pos, tank.dir, dist, blocked);
        if tank.assist && tank.want.is_some() && new.distance(pos) < dist * 0.5 {
            new = corner_slide(new, tank.dir, dist, blocked).unwrap_or(new);
        }
        tank.blocked = go && new.distance(pos) < dist * 0.5;
        tank.odometer += new.distance(pos);
        tf.translation.x = new.x;
        tf.translation.y = new.y;
        if crushing(new) && terrain.only(rect_at(new, size), Tile::Brick) {
            terrain.replace_in(rect_at(new, size), Tile::Brick, Tile::Empty);
            fx.write(Fx { kind: FxKind::Bricks, pos: new + tank.dir.vec() * size / 2.0 });
            sfx.write(Sfx::Brick);
        }
        if let Some(r) = rects.iter_mut().find(|(o, _)| *o == e) {
            r.1 = rect_at(new, size);
        }
    }
}

/// Touch help (owner): a player on touch controls who fires while a shell is coming at them, but facing the wrong
/// way or a little off its line, is turned (and lined up, if there is room) to shoot it down. Once per
/// `rules::RESCUE_GAP` seconds.
pub fn rescue(
    session: Res<Session>,
    terrain: Res<Terrain>,
    mut run: ResMut<StageRun>,
    mut tanks: Query<(Entity, &mut Tank, &mut Transform, &Gun), Without<Spawning>>,
    bullets: Query<(&Bullet, &Transform), Without<Tank>>,
    ids: Ids,
) {
    let versus = session.mode == Mode::Versus;
    let rects: Vec<(Entity, Rect)> = tanks.iter().map(|(e, t, tf, _)| (e, rect_at(tf.translation.xy(), t.size))).collect();
    for (e, mut tank, mut tf, gun) in tanks.iter_mut().sort_by_key::<Entity, _>(|e| order(&ids, *e)) {
        let Team::Player(i) = tank.team else { continue };
        if !tank.assist || !gun.trigger || run.rescue[i] > 0.0 {
            continue;
        }
        if bullets.iter().filter(|(b, _)| b.owner == e).count() >= gun.stats.max_bullets {
            continue;
        }
        let mut shells: Vec<(Entity, Vec2, Dir)> = bullets
            .iter()
            .filter(|(b, _)| super::combat::opposing(b.team, tank.team, versus))
            .map(|(b, btf)| (b.owner, btf.translation.xy(), b.dir))
            .collect();
        shells.sort_by_key(|s| order(&ids, s.0)); // ties go the same way on every machine
        let shells: Vec<(Vec2, Dir)> = shells.into_iter().map(|(_, p, d)| (p, d)).collect();
        let pos = tf.translation.xy();
        let Some((face, beside)) = incoming(pos, tank.size, &shells, rules::RESCUE_RANGE) else { continue };
        if face == tank.dir && beside.abs() <= 2.0 {
            continue; // the shot meets it anyway
        }
        tank.dir = face;
        let lined = pos + if face.is_vertical() { Vec2::new(beside, 0.0) } else { Vec2::new(0.0, beside) };
        let r = rect_at(lined, tank.size);
        let swimmer = session.slots[i].as_ref().is_some_and(|s| s.level >= rules::SWIM_LEVEL);
        if !terrain.blocks(r, swimmer) && !rects.iter().any(|(o, or)| *o != e && overlaps(*or, r)) {
            tf.translation.x = lined.x;
            tf.translation.y = lined.y;
        }
        run.rescue[i] = rules::RESCUE_GAP;
    }
}

pub fn fire(
    mut commands: Commands,
    mut tanks: Query<(Entity, &Tank, &mut Gun, &Transform), Without<Spawning>>,
    bullets: Query<&Bullet>,
    mut sfx: MessageWriter<Sfx>,
    mut fx: MessageWriter<Fx>,
    ids: Ids,
) {
    // Spawn order, so bullets are numbered alike on every machine.
    for (e, tank, mut gun, tf) in tanks.iter_mut().sort_by_key::<Entity, _>(|e| order(&ids, *e)) {
        if !std::mem::take(&mut gun.trigger) {
            continue;
        }
        if bullets.iter().filter(|b| b.owner == e).count() >= gun.stats.max_bullets {
            continue;
        }
        let pos = tf.translation.xy() + tank.dir.vec() * (tank.size / 2.0 - 2.0);
        commands.spawn((
            Bullet {
                owner: e,
                heavy: false,
                team: tank.team,
                dir: tank.dir,
                speed: gun.stats.bullet_speed,
                power: gun.stats.power,
                trees: gun.stats.power,
            },
            Transform::from_translation(pos.extend(0.0)),
            DespawnOnExit(Screen::Stage),
        ));
        gun.cooldown = AUTOFIRE_DELAY;
        fx.write(Fx { kind: FxKind::Muzzle(tank.dir), pos: pos + tank.dir.vec() * 2.0 });
        if matches!(tank.team, Team::Player(_)) {
            sfx.write(Sfx::Shoot);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tank_half_below_the_view_can_still_move_along_or_up() {
        let now = rect_at(Vec2::new(50.0, 102.0), 16.0); // bottom at 94, view from 100
        assert!(!leaves_view(rect_at(Vec2::new(52.0, 102.0), 16.0), now, 100.0, 308.0), "sideways");
        assert!(!leaves_view(rect_at(Vec2::new(50.0, 104.0), 16.0), now, 100.0, 308.0), "up");
        assert!(leaves_view(rect_at(Vec2::new(50.0, 100.0), 16.0), now, 100.0, 308.0), "further out");
        let inside = rect_at(Vec2::new(50.0, 120.0), 16.0);
        assert!(leaves_view(rect_at(Vec2::new(50.0, 107.0), 16.0), inside, 100.0, 308.0), "edge still holds");
    }

    #[test]
    fn corner_slide_finds_a_gap_a_cell_off() {
        // Driving up into a wall at y >= 20 with a 16-wide gap at x 64..80; the tank is at x 64 (8 too far left).
        let blocked = |p: Vec2| p.y + 8.0 > 20.0 && !(p.x - 8.0 >= 64.0 && p.x + 8.0 <= 80.0);
        let p = Vec2::new(64.0, 12.0);
        assert_eq!(corner_slide(p, Dir::Up, 1.5, blocked), Some(Vec2::new(65.5, 12.0)), "slides right, at most dist");
        assert_eq!(corner_slide(Vec2::new(40.0, 12.0), Dir::Up, 1.5, blocked), None, "no gap within a cell");
        let wall = |p: Vec2| p.y + 8.0 > 20.0;
        assert_eq!(corner_slide(p, Dir::Up, 1.5, wall), None, "a plain wall stops it");
    }

    #[test]
    fn incoming_shells_are_found_only_on_the_tanks_line() {
        let tank = Vec2::new(100.0, 100.0);
        // From the left, flying right, 5 units above the centre: face left, line 5 up.
        assert_eq!(incoming(tank, 16.0, &[(Vec2::new(40.0, 105.0), Dir::Right)], 80.0), Some((Dir::Left, 5.0)));
        // Flying away, too far, or passing beside: nothing.
        assert_eq!(incoming(tank, 16.0, &[(Vec2::new(40.0, 100.0), Dir::Left)], 80.0), None);
        assert_eq!(incoming(tank, 16.0, &[(Vec2::new(0.0, 100.0), Dir::Right)], 80.0), None);
        assert_eq!(incoming(tank, 16.0, &[(Vec2::new(100.0, 40.0), Dir::Up)], 80.0).map(|x| x.0), Some(Dir::Down));
        assert_eq!(incoming(tank, 16.0, &[(Vec2::new(115.0, 40.0), Dir::Up)], 80.0), None);
        // The nearer of two wins.
        let two = [(Vec2::new(100.0, 30.0), Dir::Up), (Vec2::new(150.0, 100.0), Dir::Left)];
        assert_eq!(incoming(tank, 16.0, &two, 80.0).map(|x| x.0), Some(Dir::Right));
    }

    #[test]
    fn advance_stops_flush() {
        // Wall at x >= 50: a 16-wide tank centred at x stops at 42.
        let wall = |p: Vec2| p.x + 8.0 > 50.0;
        let p = advance(Vec2::new(40.0, 0.0), Dir::Right, 5.0, wall);
        assert!((p.x - 42.0).abs() < 0.01, "{p}");
        let free = advance(Vec2::new(40.0, 0.0), Dir::Left, 5.0, wall);
        assert_eq!(free.x, 35.0);
    }
}
