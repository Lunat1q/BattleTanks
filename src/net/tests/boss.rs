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
        let mut shots = Vec::new();
        for _ in 0..900 {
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
    w.get_mut::<Enemy>(boss).unwrap().hp = 17;
    let mut tick = |w: &mut World| {
        step(w, &mut time, default(), default());
        w.resource_mut::<Messages<Sfx>>().drain().any(|s| s == Sfx::Barrage)
    };
    assert!((0..420).any(|_| tick(w)), "first volley");
    w.get_mut::<Enemy>(boss).unwrap().hp = 16;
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
        10,
        &mut Rng::new(42),
    );
    w.flush();
    w.entity_mut(sentry).remove::<Spawning>();
    w.get_mut::<Enemy>(sentry).unwrap().fire_in = 0.;
    w.entity_mut(boss).remove::<Spawning>();
    let mut ai = w.get_mut::<Enemy>(boss).unwrap();
    ai.attack.index = 1;
    ai.attack.remaining = 0.;
    ai.hp = 26;
    step(w, &mut time, default(), default());
    let lock = w.get::<Enemy>(boss).unwrap().attack;
    assert!(lock.warning(crate::rules::boss_kit(10), pos).unwrap().artillery);
    w.get_mut::<Enemy>(boss).unwrap().hp = 25;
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
