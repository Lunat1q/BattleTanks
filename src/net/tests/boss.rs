//! Run the real City Run simulation in the final arena, including LAN snapshot recovery.
use super::*;
use crate::game::{Enemy, Fx, FxKind, Phase, Sfx, Spawning, StageRun, boss::Beat, city::CityRun};
use crate::rules::{EnemyKind, Rank};

fn arena(district: usize) -> (App, Time) {
    let mut app = world(Mode::City, district);
    let w = app.world_mut();
    w.resource_mut::<Session>().practice = true;
    let mut time = Time::default();
    step(w, &mut time, default(), default());
    w.resource_mut::<StageRun>().phase = Phase::Play;
    step(w, &mut time, default(), default());
    (app, time)
}

#[test]
fn only_a_surviving_team_gets_the_final_district_report() {
    use crate::game::progress::Progress;
    use crate::scores::Best;
    use crate::ui::{Heading, HeadingCache};

    for (district, practice, wiped, expected, ending) in [
        (9, false, false, Screen::Results, false),
        (10, true, false, Screen::Bunker, false),
        (10, false, true, Screen::GameOver, false),
        (10, false, false, Screen::Results, true),
    ] {
        let mut app = world(Mode::City, district);
        app.init_resource::<Assets<Image>>().init_resource::<HeadingCache>().init_resource::<crate::gfx::Gfx>();
        crate::scores::plugin(&mut app);
        crate::ui::city_results::plugin(&mut app);
        let w = app.world_mut();
        w.resource_mut::<Session>().practice = practice;
        // Seed a repeat win so the test never writes progress or scores to disk.
        w.insert_resource(Progress { medals: [7; crate::rules::CITY_DISTRICTS], ..default() });
        w.resource_mut::<Best>().clear_city(false, 2, district, 1);
        let mut time = Time::default();
        step(w, &mut time, default(), default());
        w.resource_mut::<StageRun>().phase = Phase::Play;
        w.resource_mut::<StageRun>().clock = 320.;
        w.resource_mut::<CityRun>().boss_down = true;
        // One tank left, or both out on the killing tick.
        for (i, slot) in w.resource_mut::<Session>().slots.iter_mut().flatten().enumerate() {
            slot.out = i == 1 || wiped;
        }
        step(w, &mut time, default(), default());
        assert_eq!(w.resource::<StageRun>().phase, if wiped { Phase::Lost } else { Phase::Won });
        let report = w.resource::<Session>().report;
        assert!(report.frozen);
        assert_eq!(w.resource::<StageRun>().timer, if ending { 5.5 } else { 3.0 });
        if ending {
            // At four seconds the gate is still open, even across a LAN restore.
            for _ in 0..240 {
                step(w, &mut time, default(), default());
            }
            assert_eq!(*w.resource::<State<Screen>>().get(), Screen::Stage);
            let snapshot = snap::take(w);
            snap::apply(w, &snapshot).unwrap();
            w.resource_mut::<StageRun>().freeze = 1.;
            for _ in 0..89 {
                step(w, &mut time, default(), default());
            }
            assert_eq!(w.resource::<StageRun>().freeze, 1., "the battlefield stays frozen during the hold");
            assert_eq!(*w.resource::<State<Screen>>().get(), Screen::Stage);
            step(w, &mut time, default(), default());
        } else {
            w.resource_mut::<StageRun>().timer = 0.;
        }
        step(w, &mut time, default(), default());
        step(w, &mut time, default(), default());
        assert_eq!(*w.resource::<State<Screen>>().get(), expected);
        assert_eq!(w.query::<&Heading>().iter(w).any(|h| h.text == "CITY LIBERATED"), ending);
        let session = w.resource::<Session>();
        assert_eq!(session.report, report);
        assert_eq!(session.retry_city, wiped);
        assert_eq!(session.log.is_empty(), practice);
        if ending {
            assert!(w.query::<&Text>().iter(w).any(|t| t.0 == "THE CITADEL   2P   NORMAL"));
        }
    }
}

#[test]
fn goliath_and_overlord_never_fire_a_cross_with_artillery() {
    for d in [9, 10] {
        let (mut app, mut time) = arena(d);
        let w = app.world_mut();
        let boss = w.resource::<CityRun>().boss.unwrap();
        // Count muzzle flashes, including shots stopped immediately by cover. Isolate the boss's gun.
        for e in w.query_filtered::<Entity, With<Enemy>>().iter(w).collect::<Vec<_>>() {
            if e != boss {
                w.despawn(e);
            }
        }
        // Overlord completes the full command sequence between cycle entries.
        // Keep a live target for the edge strike even if both pilots stand in its path.
        shield_players(w);
        let mut shots = Vec::new();
        for _ in 0..2100 {
            step(w, &mut time, default(), default());
            let firing = w.resource_mut::<Messages<Sfx>>().drain().any(|s| s == Sfx::Barrage);
            let mut count = [0; 4];
            for fx in w.resource_mut::<Messages<Fx>>().drain() {
                if let FxKind::Muzzle(dir) = fx.kind {
                    count[Dir::ALL.iter().position(|&d| d == dir).unwrap()] += 1;
                }
            }
            if firing {
                shots.push(count);
                if shots.len() == 3 {
                    break;
                }
            }
        }
        // Up, down, left, right. The cross echoes, the edge strike fires once.
        let cross = [3; 4];
        let expected = if d == 9 { [[0, 3, 0, 3], cross, cross] } else { [cross, cross, [3, 0, 3, 0]] };
        assert_eq!(shots, expected, "district {d}");
    }
}

#[test]
fn overlord_finishes_the_echo_when_rage_starts() {
    let (mut app, mut time) = arena(10);
    let w = app.world_mut();
    let boss = w.resource::<CityRun>().boss.unwrap();
    w.get_mut::<Enemy>(boss).unwrap().hp = 45;
    let mut tick = |w: &mut World| {
        step(w, &mut time, default(), default());
        w.resource_mut::<Messages<Sfx>>().drain().any(|s| s == Sfx::Barrage)
    };
    assert!((0..420).any(|_| tick(w)), "first volley");
    w.get_mut::<Enemy>(boss).unwrap().hp = 44;
    let pending = w.get::<Enemy>(boss).unwrap().attack;
    assert_eq!(pending.beat, Beat::Echo);
    w.resource_mut::<StageRun>().freeze = 1.0;
    for _ in 0..40 {
        assert!(!tick(w));
    }
    assert_eq!(w.get::<Enemy>(boss).unwrap().attack, pending);
    let bytes = snap::take(w);
    snap::apply(w, &bytes).unwrap();
    let boss = w.resource::<CityRun>().boss.unwrap();
    assert_eq!(w.get::<Enemy>(boss).unwrap().attack, pending);
    w.resource_mut::<StageRun>().freeze = 0.0;
    assert!((1..=31).find(|_| tick(w)).is_some_and(|t| t >= 30), "echo after 0.5 s even in rage");
    let attack = w.get::<Enemy>(boss).unwrap().attack;
    assert_eq!(attack.beat, Beat::Cooldown);
    assert_eq!(attack.remaining, crate::rules::boss_barrage_gap(10, true));
    assert_eq!(attack.index, 1);
}

#[test]
fn artillery_lock_survives_resync_and_defers_the_ring_and_sentry_fire() {
    let (mut app, mut time) = arena(10);
    let w = app.world_mut();
    let boss = w.resource::<CityRun>().boss.unwrap();
    let pos = w.get::<Transform>(boss).unwrap().translation.xy();
    let sentry = crate::game::stage::spawn_enemy(
        &mut w.commands(),
        EnemyKind::Basic,
        Rank::Sentry,
        pos - Vec2::Y * 64.,
        false,
        (10, 2),
        &mut Rng::new(42),
    );
    w.flush();
    w.entity_mut(sentry).remove::<Spawning>();
    w.get_mut::<Enemy>(sentry).unwrap().fire_in = 0.;
    w.entity_mut(boss).remove::<Spawning>();
    let mut ai = w.get_mut::<Enemy>(boss).unwrap();
    ai.attack.index = 1;
    ai.attack.remaining = 0.;
    ai.hp = 67;
    step(w, &mut time, default(), default());
    let lock = w.get::<Enemy>(boss).unwrap().attack;
    assert!(lock.warning(crate::rules::boss_kit(10), pos).unwrap().artillery);
    w.get_mut::<Enemy>(boss).unwrap().hp = 66;
    let bytes = snap::take(w);
    let (mut peer, mut peer_time) = arena(10);
    let other = peer.world_mut();
    snap::apply(other, &bytes).unwrap();
    assert_eq!(snap::take(other), bytes);
    let boss = w.resource::<CityRun>().boss.unwrap();
    for t in 0..75 {
        let intent = Intent { dir: Some(Dir::Right), ..default() };
        disturb(other, t);
        step(w, &mut time, intent, default());
        step(other, &mut peer_time, intent, default());
        assert_eq!(snap::hash(w), snap::hash(other), "artillery resync, tick {t}");
        let ai = w.get::<Enemy>(boss).unwrap();
        assert_eq!(ai.phase, 1, "no new wall while dodging");
        if ai.attack.beat == Beat::Cooldown {
            break;
        }
        assert_eq!(ai.attack.target, lock.target);
        assert_eq!(ai.attack.beat, Beat::Charge, "no artillery echo");
    }
    assert_eq!(w.get::<Enemy>(boss).unwrap().attack.index, 2);
    let sentry_clock = |w: &mut World| w.query::<&Enemy>().iter(w).find(|e| e.rank == Rank::Sentry).unwrap().fire_in;
    assert_eq!(sentry_clock(w), 0.);
    step(w, &mut time, default(), default());
    step(other, &mut peer_time, default(), default());
    assert_eq!(snap::hash(w), snap::hash(other), "ring and sentry after resync");
    assert_eq!(w.get::<Enemy>(boss).unwrap().phase, 2);
    assert!(sentry_clock(w) > 0.);
}

fn shield_players(w: &mut World) {
    let players =
        w.query::<(Entity, &Tank)>().iter(w).filter(|(_, t)| matches!(t.team, Team::Player(_))).map(|(e, _)| e).collect::<Vec<_>>();
    assert_eq!(players.len(), 2);
    for e in players {
        w.entity_mut(e).remove::<Spawning>().insert(crate::game::Shield(120.));
    }
}

#[test]
fn signature_moves_resume_mid_attack_on_a_second_machine() {
    use crate::game::boss::special::stage;
    for district in 1..=10 {
        let (mut a, mut time) = arena(district);
        let w = a.world_mut();
        shield_players(w);
        let boss = w.resource::<CityRun>().boss.unwrap();
        w.entity_mut(boss).remove::<Spawning>();
        if district != 9 {
            let mut ai = w.get_mut::<Enemy>(boss).unwrap();
            ai.special.as_mut().unwrap().queued = true;
            ai.attack.remaining = 0.;
        }
        let sample = [81, 80, 83, 86, 143, 121, 67, 142, 187, 350][district - 1];
        for _ in 0..sample {
            step(w, &mut time, default(), default());
        }
        let enemy = w.get::<Enemy>(boss).unwrap();
        let s = enemy.special.as_ref().unwrap();
        if district == 9 {
            assert_ne!(s.dir, Dir::Down);
        } else {
            assert_eq!(s.tick, sample, "district {district}");
            assert_eq!(s.current(district), stage(district, sample - 1));
        }
        let before = s.tick;
        let turn = s.turn;
        w.resource_mut::<StageRun>().freeze = 1.;
        for _ in 0..10 {
            step(w, &mut time, default(), default());
        }
        let s = w.get::<Enemy>(boss).unwrap().special.as_ref().unwrap();
        assert_eq!((s.tick, s.turn), (before, turn));
        w.resource_mut::<StageRun>().freeze = 0.;
        let bytes = snap::take(w);
        let (mut second, mut clock) = arena(district);
        let peer = second.world_mut();
        snap::apply(peer, &bytes).unwrap();
        assert_eq!(snap::take(peer), bytes);
        for tick in 0..500 {
            disturb(peer, tick);
            let drive = Intent { dir: Some(if tick < 60 { Dir::Left } else { Dir::Right }), ..default() };
            step(w, &mut time, drive, default());
            step(peer, &mut clock, drive, default());
            if tick % 10 == 0 {
                assert_eq!(snap::hash(w), snap::hash(peer), "district {district} tick {tick}");
            }
            if !w.get::<Enemy>(boss).unwrap().special.as_ref().unwrap().queued && tick > 10 {
                break;
            }
        }
        assert_eq!(snap::hash(w), snap::hash(peer));
        assert!(!w.get::<Enemy>(boss).unwrap().special.as_ref().unwrap().queued, "move never ended");
    }
}

fn open_floor(d: usize) -> (App, Time, Entity, Entity, f32) {
    let (mut app, time) = arena(d);
    let w = app.world_mut();
    let boss = w.resource::<CityRun>().boss.unwrap();
    let bottom = w.resource::<crate::game::View>().bottom;
    let rows = w.resource::<crate::terrain::Terrain>().rows();
    w.insert_resource(crate::terrain::Terrain::new(rows));
    shield_players(w);
    let mut player = None;
    for (e, team) in w.query::<(Entity, &Tank)>().iter(w).map(|(e, t)| (e, t.team)).collect::<Vec<_>>() {
        let at = match team {
            Team::Player(0) => {
                player = Some(e);
                Vec2::new(104., 20.)
            }
            Team::Player(_) => Vec2::new(192., 12.),
            _ if e == boss => Vec2::new(104., 168.),
            _ => {
                w.despawn(e);
                continue;
            }
        };
        w.get_mut::<Transform>(e).unwrap().translation = at.extend(0.) + Vec3::Y * bottom;
    }
    w.entity_mut(boss).remove::<Spawning>();
    let mut ai = w.get_mut::<Enemy>(boss).unwrap();
    ai.attack.remaining = 0.;
    ai.special.as_mut().unwrap().queued = true;
    (app, time, boss, player.unwrap(), bottom)
}

#[test]
fn ram_revs_rushes_three_lengths_then_reaims_and_stops_at_steel() {
    use crate::terrain::{Terrain, Tile};
    let (mut app, mut time, boss, player, y) = open_floor(4);
    let w = app.world_mut();
    let brick = (y as usize + 120) / 4;
    w.resource_mut::<Terrain>().set(26, brick, Tile::Brick);
    let pos = |w: &World| w.get::<Transform>(boss).unwrap().translation.xy() - Vec2::Y * y;
    for _ in 0..72 {
        step(w, &mut time, default(), default())
    }
    assert_eq!(pos(w), Vec2::new(104., 168.));
    for _ in 0..42 {
        step(w, &mut time, default(), default())
    }
    assert!(pos(w).distance(Vec2::new(104., 72.)) < 0.03, "{:?}", pos(w));
    assert_eq!(w.resource::<Terrain>().get(26, brick), Tile::Empty);
    w.get_mut::<Transform>(player).unwrap().translation = Vec3::new(12., y + 72., 0.);
    let steel = (y as usize + 72) / 4;
    w.resource_mut::<Terrain>().set(12, steel, Tile::Steel);
    for _ in 114..306 {
        step(w, &mut time, default(), default())
    }
    assert!((pos(w).x - 104.).abs() < 0.01);
    assert_eq!(w.get::<Tank>(boss).unwrap().dir, Dir::Left);
    for _ in 0..42 {
        step(w, &mut time, default(), default())
    }
    assert!(w.get::<Enemy>(boss).unwrap().special.as_ref().unwrap().stopped);
    assert!((68.0..69.1).contains(&pos(w).x));
    assert_eq!(w.resource::<Terrain>().get(12, steel), Tile::Steel);
    for _ in 0..110 {
        step(w, &mut time, default(), default())
    }
    assert!(w.query::<&crate::game::Bullet>().iter(w).next().is_none());
}

#[test]
fn manta_marks_two_distinct_positions_and_never_moves() {
    use crate::terrain::{Terrain, Tile};
    let (mut app, mut time, boss, player, y) = open_floor(3);
    let w = app.world_mut();
    let at = w.get::<Transform>(boss).unwrap().translation;
    let row = (y as usize + 20) / 4;
    for _ in 0..50 {
        step(w, &mut time, default(), default())
    }
    w.get_mut::<Transform>(player).unwrap().translation.x = 48.;
    w.resource_mut::<Terrain>().set(26, row, Tile::Brick);
    for _ in 50..90 {
        step(w, &mut time, default(), default())
    }
    let parts = w.get::<Enemy>(boss).unwrap().special.as_ref().unwrap().parts;
    assert_eq!((parts[0].pos.x, parts[1].pos.x), (104., 48.));
    assert_eq!(w.resource::<Terrain>().get(26, row), Tile::Brick);
    step(w, &mut time, default(), default());
    assert_eq!(w.resource::<Terrain>().get(26, row), Tile::Empty);
    w.get_mut::<Transform>(player).unwrap().translation.x = 104.;
    w.resource_mut::<Terrain>().set(12, row, Tile::Brick);
    for _ in 91..169 {
        step(w, &mut time, default(), default())
    }
    assert_eq!(w.resource::<Terrain>().get(12, row), Tile::Empty);
    assert_eq!(w.get::<Transform>(boss).unwrap().translation, at);
}

#[test]
fn rail_locks_an_angle_then_pierces_brick_until_steel() {
    use crate::terrain::{Terrain, Tile};
    let (mut app, mut time, boss, player, y) = open_floor(7);
    let w = app.world_mut();
    let row = (y as usize + 104) / 4;
    for (r, tile) in [(row + 6, Tile::Brick), (row, Tile::Steel), (row - 4, Tile::Brick)] {
        w.resource_mut::<Terrain>().set(26, r, tile)
    }
    for _ in 0..55 {
        step(w, &mut time, default(), default())
    }
    let aim = w.get::<Enemy>(boss).unwrap().special.as_ref().unwrap().aim;
    assert_eq!(aim, Vec2::NEG_Y);
    w.get_mut::<Transform>(player).unwrap().translation.x = 48.;
    for _ in 55..94 {
        step(w, &mut time, default(), default())
    }
    assert_eq!(w.get::<Enemy>(boss).unwrap().special.as_ref().unwrap().aim, aim);
    let map = w.resource::<Terrain>();
    assert_eq!(map.get(26, row + 6), Tile::Empty);
    assert_eq!(map.get(26, row), Tile::Steel);
    assert_eq!(map.get(26, row - 4), Tile::Brick);
}

#[test]
fn all_districts_open_with_regular_fire_then_alternate_without_overlapping_attacks() {
    use crate::game::boss::special::Move;
    for district in 1..=10 {
        let (mut a, mut time) = arena(district);
        let w = a.world_mut();
        shield_players(w);
        let boss = w.resource::<CityRun>().boss.unwrap();
        for e in w.query_filtered::<Entity, With<Enemy>>().iter(w).collect::<Vec<_>>() {
            if e != boss {
                w.despawn(e);
            }
        }
        let mut regular = false;
        let mut moves = Vec::new();
        let mut barrages = 0;
        let mut active = false;
        let mut after = false;
        for _ in 0..2100 {
            step(w, &mut time, default(), default());
            let ai = w.get::<Enemy>(boss).unwrap();
            let current = ai.special.as_ref().unwrap().current(district);
            if let Some((m, t)) = current {
                assert_eq!(ai.attack.beat, Beat::Cooldown);
                assert_eq!(barrages, 1, "signature must follow a finished volley");
                if t == 0 {
                    moves.push(m)
                }
                active = true;
            } else if active {
                after = true
            }
            let complete = ai.attack.beat == Beat::Cooldown;
            let volley = w.resource_mut::<Messages<Sfx>>().drain().any(|s| s == Sfx::Barrage);
            let muzzle = w.resource_mut::<Messages<Fx>>().drain().any(|fx| matches!(fx.kind, FxKind::Muzzle(_)));
            if !volley && barrages == 0 && muzzle {
                regular = true
            }
            if volley && complete {
                barrages += 1
            }
            if barrages == 2 {
                break;
            }
        }
        use Move::*;
        let expected: &[Move] = match district {
            1 => &[Slam],
            2 => &[Hunters],
            3 => &[Mortar],
            4 => &[Rush, Rush],
            5 => &[Guns],
            6 => &[Plough],
            7 => &[Rail],
            8 => &[Trail],
            9 => &[],
            _ => &[Towers, Rush, Rail, Guns, Crown],
        };
        assert_eq!(moves, expected, "district {district}");
        assert!(regular && (district == 9 || after) && barrages == 2, "district {district}, shots {regular}, barrages {barrages}");
    }
}

#[test]
fn shootable_parts_take_their_own_damage_and_leave_the_hull_intact() {
    use crate::game::Bullet;
    for (d, frame, hp) in [(2, 1, 1), (5, 1, 3), (6, 1, 2), (8, 28, 1), (10, 1, 2)] {
        let (mut a, mut time, boss, player, _) = open_floor(d);
        let w = a.world_mut();
        for _ in 0..frame {
            step(w, &mut time, default(), default())
        }
        let enemy = w.get::<Enemy>(boss).unwrap();
        let original = enemy.hp;
        let part = enemy.special.as_ref().unwrap().parts[0];
        assert_eq!(part.hp, hp);
        for n in 1..=hp {
            let pos = part.pos - Vec2::Y * 2.;
            w.spawn((
                Bullet { owner: player, team: Team::Player(0), dir: Dir::Up, speed: 140., power: false, trees: false, heavy: false },
                Transform::from_translation(pos.extend(0.)),
            ));
            step(w, &mut time, default(), default());
            let ai = w.get::<Enemy>(boss).unwrap();
            assert_eq!(ai.special.as_ref().unwrap().parts[0].hp, hp - n, "district {d}");
            assert_eq!(ai.hp, original, "district {d}");
        }
    }
}

#[test]
fn goliath_has_an_open_rear_and_plates_stay_broken_after_rotation() {
    let mut s = crate::game::boss::special::Special::new();
    let r = crate::geom::rect_at(Vec2::ZERO, 4.);
    let mut shot = |dir| s.intercept(9, Vec2::ZERO, r, dir);
    assert!(!shot(Dir::Down));
    for _ in 0..5 {
        assert!(shot(Dir::Up))
    }
    assert!(!shot(Dir::Up));
    for _ in 0..2 {
        assert!(shot(Dir::Left))
    }
    assert!(!shot(Dir::Left));
    assert!(shot(Dir::Right));
    s.rotate(3.);
    assert_eq!(s.plates, [0, 0, 1]);
    assert!(!s.intercept(9, Vec2::ZERO, r, Dir::Right));
}

#[test]
fn slam_breaks_bricks_at_the_wavefront_and_plough_leaves_ice() {
    use crate::terrain::{Terrain, Tile};
    let (mut a, mut time, _, _, bottom) = open_floor(1);
    let w = a.world_mut();
    let row = (bottom as usize + 168) / 4;
    w.resource_mut::<Terrain>().set(40, row, Tile::Brick);
    w.resource_mut::<Terrain>().set(39, row, Tile::Steel);
    for _ in 0..90 {
        step(w, &mut time, default(), default())
    }
    assert_eq!(w.resource::<Terrain>().get(40, row), Tile::Brick);
    for _ in 0..13 {
        step(w, &mut time, default(), default())
    }
    assert_eq!(w.resource::<Terrain>().get(40, row), Tile::Empty);
    assert_eq!(w.resource::<Terrain>().get(39, row), Tile::Steel);
    let (mut a, mut time, boss, _, bottom) = open_floor(6);
    let w = a.world_mut();
    for _ in 0..150 {
        step(w, &mut time, default(), default())
    }
    assert_eq!(w.resource::<Terrain>().at(104., bottom + 136.), Tile::Ice);
    let blade = w.get::<Enemy>(boss).unwrap().special.as_ref().unwrap().parts[0];
    assert!(blade.pos.y < bottom + 90. && blade.hp == 2);
}

#[test]
fn goliath_calls_one_sentry_at_a_time_on_its_own_slower_clock() {
    let (mut app, mut time) = arena(9);
    let w = app.world_mut();
    shield_players(w);
    let boss = w.resource::<CityRun>().boss.unwrap();
    let max = w.get::<Enemy>(boss).unwrap().max_hp;
    w.get_mut::<Enemy>(boss).unwrap().hp = max * 3 / 5;
    let mut calls = Vec::new();
    let mut alive = Vec::new();
    for tick in 0..3300 {
        step(w, &mut time, default(), default());
        let now: Vec<_> = w.query::<(Entity, &Enemy)>().iter(w).filter(|(_, e)| e.rank == Rank::Sentry).map(|(e, _)| e).collect();
        assert!(now.len() <= 1, "tick {tick}");
        if !now.is_empty() && now != alive {
            calls.push(tick);
        }
        // The second one stays up over the next call, which then brings nothing.
        if calls.len() == 1 {
            now.iter().for_each(|&e| _ = w.despawn(e));
        }
        alive = now;
    }
    assert_eq!(calls.len(), 2, "{calls:?}");
    assert!(calls[1] - calls[0] >= 18 * 60, "{calls:?}");
}
