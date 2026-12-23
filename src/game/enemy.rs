//! Enemy AI: wander with a pull towards the base or a player, look for a way out when blocked (`unstick`), fire
//! at random.
//! Deliberately simple and a bit dumb, like the classic.

use super::stage::BASE_POS;
use super::*;
use crate::geom::FIELD;
use crate::rng::Rng;

/// Turrets sit in a full-width wall: a sideways shot only hits the wall, so they aim up or down only. Swinging
/// sideways at a player beside them let the other one shoot them from below unanswered.
pub fn turret_dir(pos: Vec2, target: Vec2) -> Dir {
    if target.y > pos.y { Dir::Up } else { Dir::Down }
}

/// Would a shell from `pos` heading `dir` fly into side `side`'s base or its brick ring? A VERSUS NPC holds its
/// fire then (owner: they shot holes in their own ring).
/// `field`: the square field's width (`FIELD`, twice that on LARGE).
pub fn into_own_fort(pos: Vec2, dir: Dir, side: usize, field: f32) -> bool {
    let mid = field / 2.0;
    let fort = Rect::new(mid - 16.0, 0.0, mid + 16.0, 24.0);
    let fort = if side == 0 { fort } else { Rect::new(field - fort.max.x, field - fort.max.y, field - fort.min.x, field - fort.min.y) };
    // The shell's lane: 4 wide, from the tank to past the field's edge.
    let lane = Rect::from_corners(pos, pos + dir.vec() * 2.0 * field).inflate(2.0);
    crate::geom::overlaps(lane, fort)
}

/// Seconds to the next shot once the gun faces `new` instead of `old`: a turn waits at least `rules::AIM_TIME`.
pub fn aim_hold(fire_in: f32, old: Dir, new: Dir) -> f32 {
    if old == new { fire_in } else { fire_in.max(crate::rules::AIM_TIME) }
}

/// A tank that has just run into something (blocked, and not already pausing) waits this long before it turns.
pub fn block_pause(blocked: bool, turn_in: f32, roll: f32) -> Option<f32> {
    let (lo, hi) = crate::rules::BLOCK_WAIT;
    (blocked && turn_in > hi).then_some(lo + (hi - lo) * roll)
}

/// Pick a heading. Pure so it can be tested; `roll` in [0, 1).
pub fn choose_dir(pos: Vec2, target: Vec2, current: Dir, blocked: bool, roll: f32, roll2: f32) -> Dir {
    if roll < 0.45 {
        // Head for the target along the longer axis (or the other one if that is what's blocked).
        let d = target - pos;
        let horizontal = if d.x > 0.0 { Dir::Right } else { Dir::Left };
        let vertical = if d.y > 0.0 { Dir::Up } else { Dir::Down };
        let (first, second) = if d.x.abs() > d.y.abs() { (horizontal, vertical) } else { (vertical, horizontal) };
        return if blocked && first == current { second } else { first };
    }
    // Weighted wander, biased downwards (towards the base side).
    let pick = match roll2 {
        r if r < 0.4 => Dir::Down,
        r if r < 0.6 => Dir::Left,
        r if r < 0.8 => Dir::Right,
        _ => Dir::Up,
    };
    if blocked && pick == current {
        Dir::ALL[(Dir::ALL.iter().position(|&d| d == pick).unwrap() + 1 + (roll2 * 30.0) as usize % 3) % 4]
    } else {
        pick
    }
}

/// `choose_dir` for a tank whose way forward is up (a VERSUS NPC of player 1): the same pick in the field turned
/// 180 degrees, so its wander drifts up towards the other side.
pub fn choose_dir_up(pos: Vec2, target: Vec2, current: Dir, blocked: bool, roll: f32, roll2: f32) -> Dir {
    let f = Vec2::splat(FIELD);
    turned(choose_dir(f - pos, f - target, turned(current), blocked, roll, roll2))
}

fn turned(d: Dir) -> Dir {
    match d {
        Dir::Up => Dir::Down,
        Dir::Down => Dir::Up,
        Dir::Left => Dir::Right,
        Dir::Right => Dir::Left,
    }
}

pub fn think(
    time: Res<Time>,
    run: Res<StageRun>,
    session: Res<Session>,
    base: Query<&Transform, (With<Base>, Without<Tank>)>,
    mut rng: ResMut<Rng>,
    terrain: Res<crate::terrain::Terrain>,
    players: Query<(&Transform, &Tank), (Without<Enemy>, Without<Spawning>)>,
    mut enemies: Query<(Entity, &Transform, &mut Tank, &mut Gun, &mut Enemy), Without<Spawning>>,
    arriving: Query<(&Transform, &Tank), With<Spawning>>,
    view: Res<View>,
    ids: Ids,
) {
    let dt = time.delta_secs();
    // Classic has one base (BOOT CAMP's sits on its top screen); VERSUS NPCs aim at theirs below, City Run has none.
    let base_at = base.iter().next().map(|tf| tf.translation.xy());
    // Spawn order: on a tie for nearest (an enemy halfway between the two players) the first one wins.
    let player_pos: Vec<Vec2> = players
        .iter()
        .sort_by_key::<Entity, _>(|e| order(&ids, *e))
        .filter(|(_, t)| matches!(t.team, Team::Player(_)))
        .map(|(tf, _)| tf.translation.xy())
        .collect();
    // VERSUS NPCs hunt the other side: its player and its NPCs (spawn order again, for ties).
    let npcs: Vec<(Team, Vec2)> =
        enemies.iter().sort_by_key::<Entity, _>(|e| order(&ids, *e)).map(|(_, tf, t, ..)| (t.team, tf.translation.xy())).collect();
    let tanks: Vec<(Team, Vec2)> =
        players.iter().sort_by_key::<Entity, _>(|e| order(&ids, *e)).map(|(tf, t)| (t.team, tf.translation.xy())).chain(npcs).collect();
    // What a boss has to drive round, and whom it hunts (spawn order, for ties).
    let boss = enemies.iter().find(|e| e.4.rank == Rank::Boss).map(|e| e.0);
    let (mut hulls, mut prey) = (Vec::new(), Vec::new());
    if boss.is_some() {
        let hull = |tf: &Transform, t: &Tank| crate::geom::rect_at(tf.translation.xy(), t.size);
        hulls.extend(players.iter().chain(&arriving).map(|(tf, t)| hull(tf, t)));
        hulls.extend(enemies.iter().filter(|e| Some(e.0) != boss).map(|(_, tf, t, ..)| hull(tf, t)));
        let sorted = players.iter().sort_by_key::<Entity, _>(|e| order(&ids, *e));
        prey.extend(sorted.map(|(tf, t)| (tf.translation.xy(), t.dir)));
    }
    // Spawn order: each enemy draws from the shared dice, so the order decides who gets which roll.
    for (_, tf, mut tank, mut gun, mut ai) in enemies.iter_mut().sort_by_key::<Entity, _>(|e| order(&ids, *e)) {
        let frozen = match tank.team {
            Team::Npc(side) => run.frozen[side] > 0.0,
            _ => run.freeze > 0.0,
        };
        if frozen || ai.special.as_ref().is_some_and(|s| s.tick > 0) {
            tank.want = None;
            gun.trigger = false;
            continue;
        }
        let pos = tf.translation.xy();
        let nearest = player_pos.iter().copied().min_by(|a, b| a.distance(pos).total_cmp(&b.distance(pos)));
        if ai.rank == Rank::Sentry {
            continue; // fires on its own clock (`boss`)
        }
        let (lo, hi) = ai.rank.fire_gap(session.stage);
        if ai.rank == Rank::Turret {
            // Bolted to the wall: swing the gun towards the nearest player and keep shooting.
            if let Some(p) = nearest {
                let dir = turret_dir(pos, p);
                ai.fire_in = aim_hold(ai.fire_in, tank.dir, dir);
                tank.dir = dir;
            }
            ai.fire_in -= dt;
            gun.trigger = nearest.is_some() && ai.fire_in <= 0.0;
            if gun.trigger {
                ai.fire_in = rng.range(lo, hi);
            }
            continue;
        }
        if ai.rank == Rank::Boss {
            if ai.attack.beat != boss::Beat::Cooldown {
                // The warning: it stands (`boss::act`) and looks for its way afresh afterwards.
                tank.want = None;
                gun.trigger = false;
                ai.turn_in = 0.0;
                continue;
            }
            let Enemy { route, turn_in, fire_in, hp, .. } = &mut *ai;
            *turn_in -= dt;
            route.keep -= dt;
            if *turn_in <= 0.0 || tank.blocked || (tank.want.is_some() && tank.odometer >= route.leg) {
                let me = boss::drive::Hull { pos, dir: tank.dir, blocked: tank.blocked, odometer: tank.odometer, hp: *hp };
                let style = crate::rules::boss_style(session.stage, route.picks);
                let (want, face, look) = boss::drive::decide(route, &style, &me, &terrain, view.bottom, &prey, &hulls, &mut rng);
                *turn_in = look;
                *fire_in = aim_hold(*fire_in, tank.dir, face);
                tank.want = want;
                if want.is_none() {
                    tank.dir = face;
                }
            }
            // A rush can leave it off the grid: slide round the corner it catches on.
            tank.assist = true;
            *fire_in -= dt;
            gun.trigger = *fire_in <= 0.0;
            if gun.trigger {
                *fire_in = rng.range(lo, hi);
            }
            continue;
        }
        ai.turn_in -= dt;
        if let Some(wait) = block_pause(tank.blocked, ai.turn_in, rng.f32()) {
            // Just ran into something: half the time shoot it (still facing it), turn once the pause is over.
            ai.turn_in = wait;
            if rng.chance(0.5) {
                ai.fire_in = 0.0;
            }
        }
        if ai.turn_in <= 0.0 || tank.want.is_none() {
            let (target, up) = match tank.team {
                // VERSUS NPC: 60 % the other base, 40 % the nearest hostile tank.
                Team::Npc(side) => {
                    let hostile = tanks.iter().filter(|(t, _)| t.side() != Some(side)).map(|(_, p)| *p);
                    let near = hostile.min_by(|a, b| a.distance(pos).total_cmp(&b.distance(pos)));
                    let base = super::versus::bases(terrain.width())[1 - side];
                    (near.filter(|_| rng.chance(0.4)).unwrap_or(base), side == 0)
                }
                // Mostly the base; sometimes the nearest player. No base (City Run): always the players.
                _ => match (nearest, base_at) {
                    (Some(p), b) if b.is_none() || rng.chance(0.35) => (p, false),
                    (_, b) => (b.unwrap_or(BASE_POS), false),
                },
            };
            let roll = rng.f32();
            let pick = if up { choose_dir_up } else { choose_dir };
            let mut want = pick(pos, target, tank.dir, tank.blocked, roll, rng.f32());
            if tank.blocked {
                let ways = Dir::ALL.map(|d| super::unstick::way(&terrain, pos, tank.size, tank.dir, d));
                want = super::unstick::unstick(ways, tank.dir, want, rng.f32());
                if want == tank.dir {
                    ai.fire_in = 0.0; // buried in brick: keep facing it and shoot it away
                }
            }
            tank.want = Some(want);
            let (t0, t1) = ai.kind.turn_gap();
            ai.turn_in = rng.range(t0, t1);
            // `drive` turns the tank before `fire` this frame, so the turn holds the shot, not the old heading.
            ai.fire_in = aim_hold(ai.fire_in, tank.dir, want);
        }
        ai.fire_in -= dt;
        gun.trigger = ai.fire_in <= 0.0;
        if gun.trigger {
            ai.fire_in = rng.range(lo, hi);
            if let Team::Npc(side) = tank.team {
                gun.trigger = !into_own_fort(pos, tank.dir, side, terrain.width());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_boxed_in_tank_turns_a_few_times_a_second_not_every_frame() {
        // Blocked every frame for 3 s at 60 fps, `think`'s timer loop: it used to re-pick (and maybe fire) 180 times.
        let (mut turn_in, mut turns) = (2.0, 0);
        for _ in 0..180 {
            turn_in -= 1.0 / 60.0;
            if let Some(wait) = block_pause(true, turn_in, 0.0) {
                turn_in = wait;
            }
            if turn_in <= 0.0 {
                turns += 1;
                turn_in = EnemyKind::Basic.turn_gap().0;
            }
        }
        assert!((3..=12).contains(&turns), "{turns} turns in 3 s");
        assert_eq!(block_pause(false, 2.0, 0.5), None, "not blocked: no pause");
        assert_eq!(block_pause(true, 0.3, 0.5), None, "already pausing: the pause runs out");
    }

    #[test]
    fn a_turn_holds_the_next_shot() {
        assert_eq!(aim_hold(0.0, Dir::Up, Dir::Left), crate::rules::AIM_TIME);
        assert_eq!(aim_hold(1.2, Dir::Up, Dir::Left), 1.2, "a later shot stays later");
        assert_eq!(aim_hold(0.0, Dir::Up, Dir::Up), 0.0, "no turn, no wait");
    }

    #[test]
    fn hunting_goes_along_longer_axis() {
        let d = choose_dir(Vec2::new(100.0, 200.0), BASE_POS, Dir::Down, false, 0.1, 0.0);
        assert_eq!(d, Dir::Down);
        let d = choose_dir(Vec2::new(10.0, 20.0), BASE_POS, Dir::Down, false, 0.1, 0.0);
        assert_eq!(d, Dir::Right);
    }

    #[test]
    fn turret_never_aims_into_its_wall() {
        let t = Vec2::new(100.0, 300.0);
        assert_eq!(turret_dir(t, Vec2::new(80.0, 296.0)), Dir::Down, "player beside it, a bit lower");
        assert_eq!(turret_dir(t, Vec2::new(180.0, 300.0)), Dir::Down);
        assert_eq!(turret_dir(t, Vec2::new(100.0, 340.0)), Dir::Up);
    }

    #[test]
    fn blocked_never_repeats_the_blocked_heading() {
        for i in 0..100 {
            let r = i as f32 / 100.0;
            for cur in Dir::ALL {
                let d = choose_dir(Vec2::new(100.0, 200.0), BASE_POS, cur, true, r, r);
                assert_ne!(d, cur, "roll {r} cur {cur:?}");
            }
        }
    }

    #[test]
    fn npcs_never_fire_into_their_own_base_or_ring() {
        // Player 1's base is bottom centre, its ring x 88..120, y 0..24.
        assert!(into_own_fort(Vec2::new(104.0, 100.0), Dir::Down, 0, FIELD), "straight down onto the base");
        assert!(into_own_fort(Vec2::new(90.0, 100.0), Dir::Down, 0, FIELD), "onto the ring's edge");
        assert!(into_own_fort(Vec2::new(8.0, 16.0), Dir::Right, 0, FIELD), "across the back row into the ring");
        assert!(!into_own_fort(Vec2::new(8.0, 30.0), Dir::Right, 0, FIELD), "just above the ring");
        assert!(!into_own_fort(Vec2::new(104.0, 100.0), Dir::Up, 0, FIELD), "away from it");
        assert!(!into_own_fort(Vec2::new(104.0, 100.0), Dir::Down, 1, FIELD), "the other base is fair game");
        assert!(into_own_fort(Vec2::new(104.0, 100.0), Dir::Up, 1, FIELD));
        assert!(into_own_fort(Vec2::new(200.0, 192.0), Dir::Left, 1, FIELD), "player 2's back row");
        let large = 2.0 * FIELD;
        assert!(into_own_fort(Vec2::new(208.0, 300.0), Dir::Down, 0, large), "LARGE: the base is in the middle");
        assert!(!into_own_fort(Vec2::new(104.0, 300.0), Dir::Down, 0, large), "the classic spot is open ground there");
        assert!(into_own_fort(Vec2::new(208.0, 100.0), Dir::Up, 1, large));
    }

    #[test]
    fn player_one_npcs_wander_up_towards_the_other_side() {
        // Wander roll 0.1 is "towards the base side": down for enemies and player 2's NPCs, up for player 1's.
        assert_eq!(choose_dir(Vec2::splat(100.0), Vec2::ZERO, Dir::Left, false, 0.9, 0.1), Dir::Down);
        assert_eq!(choose_dir_up(Vec2::splat(100.0), Vec2::ZERO, Dir::Left, false, 0.9, 0.1), Dir::Up);
        // Heading for a target still heads for it.
        assert_eq!(choose_dir_up(Vec2::new(104.0, 20.0), Vec2::new(104.0, 200.0), Dir::Left, false, 0.1, 0.5), Dir::Up);
    }
}
