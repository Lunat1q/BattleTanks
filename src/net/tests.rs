//! Determinism guard: two headless worlds, same seed, same inputs, one of them disturbed the way rendering
//! disturbs a real machine (extra components on sim entities, junk entities, so archetype and entity order differ).
//! Their stage hashes must agree tick for tick; a forced desync must heal through a snapshot.

use super::lockstep::step;
use super::snap;
use crate::game::{Mode, Screen, Session, Slot, Tank, Team};
use crate::geom::Dir;
use crate::input::{Device, DeviceIntents, Intent};
use crate::rng::Rng;
use bevy::prelude::*;
use bevy::state::app::StatesPlugin;
use bevy::window::AppLifecycle;

mod boss;
mod boss_drive;

/// What gfx does to a sim entity: a component the simulation never reads.
#[derive(Component)]
struct Look;

fn world(mode: Mode, stage: usize) -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StatesPlugin))
        .add_message::<AppLifecycle>()
        .insert_resource(crate::settings::Settings::default())
        .insert_resource(crate::Platform::default())
        .init_resource::<DeviceIntents>()
        .init_resource::<super::Net>()
        .add_plugins(crate::game::plugin)
        .insert_resource(Rng::new(42));
    app.finish();
    app.cleanup();
    app.update();
    let mut s = app.world_mut().resource_mut::<Session>();
    s.slots = [Some(Slot::new(Device::Net(0))), Some(Slot::new(Device::Net(1)))];
    (s.mode, s.stage) = (mode, stage);
    if mode == Mode::Versus {
        // Map `stage`, armies of 20, best of 3: rounds end, results come, A (in `play`) starts the next.
        app.insert_resource(crate::game::versus::Match::new(stage, 20, 3));
    }
    app.world_mut().resource_mut::<NextState<Screen>>().set(Screen::Stage);
    app
}

/// Busy made-up play for player `p` at tick `t`: wander, mostly upwards, fire a lot but only up (so they don't shoot
/// their own base), A now and then (borrows a tank when out).
fn play(p: u32, t: u32) -> Intent {
    let mut r = Rng::new((t / 25) as u64 * 7 + p as u64 + 1);
    let dir = r.chance(0.85).then(|| r.pick(&[Dir::Up, Dir::Up, Dir::Left, Dir::Right, Dir::Down]));
    let up = dir == Some(Dir::Up);
    Intent { dir, fire: up && t % 30 < 18, fire_pressed: up && t.is_multiple_of(30), confirm: t % 200 == 100, ..default() }
}

/// Junk the other machine wouldn't have: re-tag some sim entities, spawn and drop loose entities.
fn disturb(world: &mut World, t: u32) {
    let mut q = world.query_filtered::<Entity, With<Tank>>();
    let tanks: Vec<Entity> = q.iter(world).collect();
    if let Some(&e) = tanks.get(t as usize % tanks.len().max(1)) {
        if t.is_multiple_of(3) {
            world.entity_mut(e).insert(Look);
        } else {
            world.entity_mut(e).remove::<Look>();
        }
    }
    let junk = world.spawn(Transform::default()).id();
    if t.is_multiple_of(2) {
        world.despawn(junk);
    }
}

fn run(mode: Mode, stage: usize, ticks: u32) -> (Vec<u64>, App, App) {
    let (mut a, mut b) = (world(mode, stage), world(mode, stage));
    let (mut ta, mut tb) = (Time::default(), Time::default());
    let mut hashes = Vec::new();
    for t in 0..ticks {
        step(a.world_mut(), &mut ta, play(0, t), play(1, t));
        disturb(b.world_mut(), t);
        step(b.world_mut(), &mut tb, play(0, t), play(1, t));
        next_round(a.world_mut());
        next_round(b.world_mut());
        if t % 30 == 0 {
            let (ha, hb) = (snap::hash(a.world_mut()), snap::hash(b.world_mut()));
            assert_eq!(ha, hb, "{mode:?} {stage}: worlds drifted apart by tick {t}");
            hashes.push(ha);
        }
    }
    (hashes, a, b)
}

/// What VERSUS results do on A (the ui isn't in these worlds): the next round on the same map.
fn next_round(world: &mut World) {
    if *world.resource::<State<Screen>>().get() == Screen::VersusResults {
        world.resource_mut::<crate::game::versus::Match>().round += 1;
        world.resource_mut::<NextState<Screen>>().set(Screen::Stage);
    }
}

fn live(world: &mut World) -> usize {
    world.query::<&crate::game::NetId>().iter(world).count()
}

#[test]
fn classic_stage_stays_in_step() {
    let (mut hashes, _, _) = run(Mode::Classic, 3, 1800);
    hashes.dedup();
    assert!(hashes.len() > 20, "the stage should be moving for a while, not over at once ({} states)", hashes.len());
}

#[test]
fn city_run_stays_in_step() {
    let (mut hashes, a, _) = run(Mode::City, 2, 1800);
    assert!(a.world().contains_resource::<crate::game::city::CityRun>());
    hashes.dedup();
    assert!(hashes.len() > 40, "{} states", hashes.len());
}

#[test]
fn versus_stays_in_step() {
    let (mut hashes, a, _) = run(Mode::Versus, 4, 4800);
    hashes.dedup();
    assert!(hashes.len() > 60, "{} states", hashes.len());
    let duel = a.world().resource::<crate::game::versus::Match>();
    assert!(duel.round > 1, "rounds ended and the next began in step (round {})", duel.round);
}

#[test]
fn a_desync_heals_through_the_host_snapshot() {
    heal(Mode::City, 1);
}

#[test]
fn a_versus_desync_heals_too() {
    heal(Mode::Versus, 2);
}

fn heal(mode: Mode, stage: usize) {
    let (_, mut a, mut b) = run(mode, stage, 600);
    assert_eq!(*a.world().resource::<State<Screen>>().get(), Screen::Stage, "still playing");
    assert!(live(a.world_mut()) > 3, "tanks and bullets about");
    let mut q = b.world_mut().query::<(&Tank, &mut Transform)>();
    if let Some((_, mut tf)) = q.iter_mut(b.world_mut()).find(|(t, _)| t.team == Team::Player(0)) {
        tf.translation.x += 0.5;
    }
    assert_ne!(snap::hash(a.world_mut()), snap::hash(b.world_mut()), "the nudge shows");
    // What the lockstep does after a flagged tick: the host takes its snapshot and both worlds load it.
    let bytes = snap::take(a.world_mut());
    assert!(snap::apply(a.world_mut(), &bytes).is_some() && snap::apply(b.world_mut(), &bytes).is_some());
    assert_eq!(snap::take(b.world_mut()), bytes, "the snapshot is the whole stage");
    let (mut ta, mut tb) = (Time::default(), Time::default());
    for t in 600..1500 {
        step(a.world_mut(), &mut ta, play(0, t), play(1, t));
        disturb(b.world_mut(), t);
        step(b.world_mut(), &mut tb, play(0, t), play(1, t));
        assert_eq!(snap::hash(a.world_mut()), snap::hash(b.world_mut()), "back in step after the resync, tick {t}");
    }
}

#[test]
fn a_snapshot_off_the_stage_loads_nothing() {
    let mut a = world(Mode::Classic, 1);
    a.world_mut().resource_mut::<NextState<Screen>>().set(Screen::Title);
    let mut t = Time::default();
    step(a.world_mut(), &mut t, Intent::default(), Intent::default());
    let bytes = snap::take(a.world_mut());
    assert!(snap::apply(a.world_mut(), &bytes).is_none());
    assert!(snap::apply(a.world_mut(), b"\x01garbage").is_none());
}

#[test]
fn both_peers_keep_their_full_save_when_leaving_lan() {
    use super::{Conn, Hello, OwnProgress, Progress, Settings};
    let host = Progress { unlocked: 2, classic: 3, easy_unlocked: 7, easy_classic: 10, drill: true, ..default() };
    let graduate = Progress { drill: true, ..default() };
    for easy_mode in [false, true] {
        for (me, before) in [(0, host), (0, graduate), (1, graduate)] {
            let mut app = world(Mode::Classic, 1);
            let w = app.world_mut();
            w.insert_resource(before);
            let local_easy = if me == 0 { easy_mode } else { !easy_mode };
            w.resource_mut::<Settings>().easy_mode = local_easy;
            let shared = if me == 0 { before } else { host };
            let hello = Hello {
                easy_mode,
                unlocked: shared.open(Mode::City, easy_mode) as u8,
                classic: shared.open(Mode::Classic, easy_mode) as u8,
                seed: 42,
                ..default()
            };
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let conn = Conn::connect(listener.local_addr().unwrap()).unwrap();
            let (_peer, _) = listener.accept().unwrap();
            let (theirs, ours) = if me == 0 { (default(), hello) } else { (hello, default()) };
            super::start(w, (conn, theirs, me, ours));
            assert_eq!(w.resource::<OwnProgress>().0, Some(before));
            assert_eq!(w.resource::<Progress>().open(Mode::Classic, easy_mode), shared.open(Mode::Classic, easy_mode));
            super::finish(w, String::new());
            assert_eq!(*w.resource::<Progress>(), before);
            assert_eq!(w.resource::<OwnProgress>().0, None);
            assert_eq!(w.resource::<Settings>().easy_mode, local_easy);
        }
    }
}

#[test]
fn distinct_screens_have_distinct_snapshots() {
    use Screen::*;
    let screens = [
        Title,
        Play,
        Stage,
        Results,
        GameOver,
        Settings,
        Controls,
        CityMap,
        StageSelect,
        Board,
        HiScores,
        Lan,
        Achievements,
        Unlocks,
        Bunker,
        VersusSetup,
        Draft,
        VersusResults,
    ];
    let mut app = world(Mode::Classic, 1);
    let w = app.world_mut();
    let mut seen = std::collections::HashSet::new();
    for screen in screens {
        w.insert_resource(State::new(screen));
        assert!(seen.insert(snap::take(w)), "duplicate screen ID for {screen:?}");
    }
}

#[test]
fn resync_preserves_timed_drops_and_permanent_stashes() {
    use crate::game::{Expires, PowerUp, Stash};
    use crate::rules::PowerKind;
    let mut app = world(Mode::Classic, 1);
    let w = app.world_mut();
    step(w, &mut Time::default(), default(), default());
    w.spawn((PowerUp(PowerKind::Star), Expires(7.5), Transform::from_xyz(112., 80., 0.)));
    w.spawn((PowerUp(PowerKind::Tank), Stash, Transform::from_xyz(48., 80., 0.)));
    let bytes = snap::take(w);
    snap::apply(w, &bytes).unwrap();
    assert_eq!(snap::take(w), bytes);
    assert_eq!(w.query_filtered::<&Expires, Without<Stash>>().single(w).unwrap().0, 7.5);
    assert_eq!(w.query_filtered::<&PowerUp, (With<Stash>, Without<Expires>)>().single(w).unwrap().0, PowerKind::Tank);
}

#[test]
fn defeat_freezes_the_report_and_peers_retry_the_attempted_district() {
    use crate::game::{Enemy, Feat, Phase, StageRun, View, city::CityRun, progress::Progress};
    use crate::rules::{EnemyKind, Rank};
    let mut results = vec![];
    for (role, players) in [(Some(0), 2), (Some(1), 2), (None, 1), (None, 2)] {
        let mut app = world(Mode::City, 4);
        app.init_resource::<Assets<Image>>().init_resource::<crate::ui::HeadingCache>().init_resource::<crate::gfx::Gfx>();
        crate::scores::plugin(&mut app);
        crate::ui::city_results::plugin(&mut app);
        let w = app.world_mut();
        w.resource_mut::<super::Net>().me = role;
        w.resource_mut::<super::Settings>().easy_mode = true;
        w.insert_resource(Progress { unlocked: 8, ..default() });
        if players == 1 {
            w.resource_mut::<Session>().slots[1] = None;
        }
        let mut time = Time::default();
        step(w, &mut time, default(), default());
        w.resource_mut::<StageRun>().phase = Phase::Play;
        let boss = crate::game::stage::spawn_enemy(
            &mut w.commands(),
            EnemyKind::Armor,
            Rank::Boss,
            Vec2::splat(128.),
            false,
            (4, players),
            &mut Rng::new(42),
        );
        w.flush();
        w.resource_mut::<CityRun>().boss = Some(boss);
        let mut e = w.get_mut::<Enemy>(boss).unwrap();
        (e.hp, e.max_hp) = (1, 17);
        for s in w.resource_mut::<Session>().slots.iter_mut().flatten() {
            s.out = true;
            s.level = 3;
            s.lives = 0;
        }
        w.write_message(Feat::Lost { slot: 0, stunned: false });
        w.write_message(Feat::Kill { slot: 0, kind: EnemyKind::Basic, rank: Rank::Sentry });
        w.write_message(Feat::Grenade { slot: 0, count: 3 });
        step(w, &mut time, default(), default());
        let report = w.resource::<Session>().report;
        assert_eq!((report.boss_hp, report.lost, report.destroyed), (Some(6), 1, 4));
        let bytes = snap::take(w);
        w.resource_mut::<Session>().report = default();
        snap::apply(w, &bytes).unwrap();
        w.write_message(Feat::Grenade { slot: 0, count: 9 });
        w.resource_mut::<StageRun>().timer = 0.;
        step(w, &mut time, default(), default());
        assert_eq!(w.resource::<Session>().report, report);
        let confirm = Intent { confirm: true, ..default() };
        step(w, &mut time, confirm, default());
        for _ in 0..65 {
            step(w, &mut time, Intent { fire: true, ..default() }, default());
        }
        assert_eq!(*w.resource::<State<Screen>>().get(), Screen::GameOver);
        assert!(!w.resource::<Session>().log.last().unwrap().won);
        assert_eq!(*w.resource::<Progress>(), Progress { unlocked: 8, ..default() });
        if role.is_some() {
            step(w, &mut time, default(), confirm);
        } else {
            step(w, &mut time, confirm, default());
        }
        step(w, &mut time, default(), default());
        assert_eq!(*w.resource::<State<Screen>>().get(), Screen::Stage);
        assert_eq!(w.resource::<View>().bottom, 0.);
        let s = w.resource::<Session>();
        assert_eq!((s.stage, s.players(), s.report, s.log.len()), (4, players, default(), 0));
        assert!(
            s.slots
                .iter()
                .flatten()
                .all(|s| !s.out && s.level == 0 && s.lives == crate::rules::CITY_START_LIVES + crate::rules::EASY_EXTRA_LIVES)
        );
        if role.is_some() {
            results.push(snap::hash(w));
        }
    }
    assert_eq!(results[0], results[1]);
}
