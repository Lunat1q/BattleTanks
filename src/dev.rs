//! Agent/dev smoke hook: `BT_SHOT=out.png` auto-joins two keyboard players, starts `BT_STAGE`
//! (default 1; 0 = stay on the title, or `BT_SCREEN=joined` (the title with 1P joined) / `stages` (classic tiles, 9 open) /
//! `settings` / `hiscores` / `city` (district map) / `results` / `gameover` (a
//! made-up classic run, to look at the tally and the name entry)) or City Run
//! district `BT_CITY`, saves a screenshot after `BT_SHOT_AT` seconds (default 7) and quits. `BT_VIEW=<units>` pins the
//! City Run view that far up the map, to look at bastions and bosses. `BT_SCREEN=lan` the LAN CO-OP screen, `bunker` the secret bunker (`BT_TAB=1` OST, `2` sound test), `controls` (`BT_TAB=1` / `2` the keyboard tabs). In a stage,
//! `BT_PAUSE=1` opens the pause menu and `BT_FLYOUT=<secs>` fakes two unlocks that long before the shot (the achievement stars).
//! `BT_VERSUS=<map>` starts a VERSUS round on that map (`BT_ARMY=<points>` per army, default 20, 0 = none); `BT_SCREEN=versus` shows a made-up VERSUS results screen,
//! `versussetup` the VERSUS SETUP screen, `draft` the army draft.
//! `BT_DRILL=<step>` starts BOOT CAMP at that step, on its station (1 = the start; `BT_ANGER=<n>` sets the general's temper); `BT_BOSS=<district>` a bunker boss test
//! (`BT_BOSS_TEST=1` also shows the bunker's BOSSES tab: `BT_SCREEN=bunker BT_TAB=3`).
//! `BT_SOLO=1` starts a classic stage with player 1 only. `BT_SCREEN=joined2` the title with both players joined, `BT_NO_KEYS=1` a host without a keyboard (pad hints only).
//! `BT_SCREEN=touchlan` joins the phone controls and selects LAN to check translated labels and player cards.
//! `BT_STAGE=0 BT_SCREEN=finale` shows the District 10 report. `BT_CITY=10 BT_SCREEN=liberated` simulates
//! a boss kill for the gate animation. Use an isolated save folder for either, as for other results shots.
//! `BT_SEED=<n>` fixes the scene's random rolls: with `BT_REC`'s fixed clock and `BT_PILOT`, the same fight again, frame for
//! frame (e.g. one screenshot in every `BT_LANG`).
//! Inert unless `BT_SHOT` is set, or `BT_REC` (the trailer recorder, `rec`: the same scenes, no screenshot; it quits).
//! Trailer staging switches (autopilot, god mode, ...) live in `game::director`.

use crate::game::{Mode, Screen, Session, Slot, StageLog, View};
use crate::input::Device;
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};

#[derive(Resource)]
struct Shot {
    path: Option<String>,
    stage: usize,
    city: usize,
    versus: usize,
    drill: usize,
    boss: usize,
    view: Option<f32>,
    at: f32,
    t: f32,
    taken: bool,
    frames: u32,
}

pub fn plugin(app: &mut App) {
    let path = std::env::var("BT_SHOT").ok();
    if path.is_none() && std::env::var_os("BT_REC").is_none() {
        return;
    }
    let num = |k: &str, d: f32| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
    let city = num("BT_CITY", 0.0) as usize;
    if city == crate::rules::CITY_DISTRICTS && std::env::var("BT_SCREEN").as_deref() == Ok("liberated") {
        app.add_systems(Update, (|mut run: ResMut<crate::game::city::CityRun>| run.boss_down = true).run_if(in_state(Screen::Stage)));
    }
    let versus = num("BT_VERSUS", 0.0) as usize;
    let drill = num("BT_DRILL", 0.0) as usize;
    let boss = num("BT_BOSS", 0.0) as usize;
    let stage = if city > 0 || versus > 0 || drill > 0 || boss > 0 { 0 } else { num("BT_STAGE", 1.0) as usize };
    let view = std::env::var("BT_VIEW").ok().and_then(|v| v.parse().ok());
    // `BT_ACHIEVE=1`: achievements on, the host calls only logged, to look at the menu and the run summary.
    if std::env::var("BT_ACHIEVE").is_ok() {
        app.world_mut().resource_mut::<crate::Platform>().achieve = Some(|k, n| info!("achieve: {k} {n}"));
    }
    if std::env::var("BT_NO_KEYS").is_ok() {
        app.world_mut().resource_mut::<crate::Platform>().keyboard = false;
    }
    if std::env::var("BT_BOSS_TEST").is_ok() || std::env::var("BT_BOSS").is_ok() {
        app.world_mut().resource_mut::<crate::Platform>().boss_test = true;
    }
    if std::env::var("BT_SCREEN").as_deref() == Ok("touchlan") {
        app.add_systems(OnEnter(Screen::Title), |mut menu: ResMut<crate::ui::title::TitleMenu>| {
            menu.sel = 1;
        });
    }
    app.insert_resource(Shot { path, stage, city, versus, drill, boss, view, at: num("BT_SHOT_AT", 7.0), t: 0.0, taken: false, frames: 0 })
        .add_systems(Update, run);
}

fn run(
    mut commands: Commands,
    time: Res<Time>,
    mut shot: ResMut<Shot>,
    mut session: ResMut<Session>,
    state: Res<State<Screen>>,
    mut next: ResMut<NextState<Screen>>,
    mut exit: MessageWriter<AppExit>,
    mut view: ResMut<View>,
    mut rec: ResMut<crate::achieve::Record>,
    mut progress: ResMut<crate::game::progress::Progress>,
    mut paused: ResMut<crate::game::Paused>,
    drill: Option<ResMut<crate::game::drill::Drill>>,
    terrain: Option<Res<crate::terrain::Terrain>>,
    mut tanks: Query<(&crate::game::Tank, &mut Transform)>,
    mut rng: ResMut<crate::rng::Rng>,
) {
    // Up to the frame that starts the scene, so nothing rolled on the title counts.
    if let Some(seed) = std::env::var("BT_SEED").ok().and_then(|v| v.parse().ok()).filter(|_| *state.get() == Screen::Title) {
        *rng = crate::rng::Rng::new(seed);
    }
    shot.t += time.delta_secs();
    shot.frames += 1;
    if shot.stage > 0 && *state.get() == Screen::Title && session.players() == 0 {
        // `BT_SOLO=1`: player 1 only (a lone tank for a calm trailer opening).
        let two = if std::env::var("BT_SOLO").is_ok() { None } else { Some(Slot::new(Device::KeysRight)) };
        session.slots = [Some(Slot::new(Device::KeysLeft)), two];
        session.stage = shot.stage;
        next.set(Screen::Stage);
    }
    // `BT_BOT=1`: player 2 is the CPU (`game::bot`).
    let versus = shot.versus > 0 || matches!(std::env::var("BT_SCREEN").as_deref(), Ok("draft" | "versus" | "versussetup"));
    let two = if versus && std::env::var("BT_BOT").is_ok() { Device::Bot } else { Device::KeysRight };
    let keys = || [Some(Slot::new(Device::KeysLeft)), std::env::var("BT_SOLO").is_err().then(|| Slot::new(two))];
    if shot.city > 0 && *state.get() == Screen::Title && session.players() == 0 {
        session.slots = keys();
        session.mode = Mode::City;
        session.stage = shot.city;
        next.set(Screen::Stage);
    }
    if shot.versus > 0 && *state.get() == Screen::Title && session.players() == 0 {
        session.slots = keys();
        session.mode = Mode::Versus;
        let army = std::env::var("BT_ARMY").ok().and_then(|v| v.parse().ok()).unwrap_or(crate::rules::ARMY_BUDGET);
        // `BT_LARGE=1`: map `BT_VERSUS` among the LARGE ones.
        let large = std::env::var("BT_LARGE").is_ok();
        commands.insert_resource(crate::game::versus::Match { large, ..crate::game::versus::Match::new(shot.versus, army, 3) });
        next.set(Screen::Stage);
    }
    if (shot.drill > 0 || shot.boss > 0) && *state.get() == Screen::Title && session.players() == 0 {
        session.slots = keys();
        (session.mode, session.stage) = if shot.drill > 0 { (Mode::Drill, 1) } else { (Mode::City, shot.boss) };
        session.practice = true;
        next.set(Screen::Stage);
    }
    if let Some(mut d) = drill.filter(|d| d.step == 0 && shot.drill > 1) {
        d.step = (shot.drill - 1).min(crate::game::drill::STEPS.len() - 1);
        // On to that step's station: the view and the tanks, at its bottom.
        use crate::game::drill::{STATIONS, STEPS};
        view.bottom = STATIONS[STEPS[d.step].at].bottom;
        for (tank, mut tf) in &mut tanks {
            if let (crate::game::Team::Player(i), Some(ter)) = (tank.team, terrain.as_deref()) {
                let at = crate::game::stage::respawn_point(crate::game::stage::PLAYER_SPAWNS[i], view.bottom, ter, None);
                tf.translation = at.extend(tf.translation.z);
            }
        }
        // `BT_ANGER=<n>`: the general's temper (on the last step, 4+ shows his angry face).
        d.anger = std::env::var("BT_ANGER").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
    }
    if let Some(v) = shot.view.filter(|_| *state.get() == Screen::Stage) {
        view.bottom = v;
    }
    let lead = std::env::var("BT_FLYOUT").ok().and_then(|v| v.parse::<f32>().ok());
    if let Some(lead) = lead.filter(|&l| *state.get() == Screen::Stage && shot.t > shot.at - l && rec.news.is_empty()) {
        info!("smoke: two unlocks {lead} s before the shot");
        rec.news = vec!["first_blood", "stage_1"];
    }
    // HUD only: player 2 shown out with this much borrow wait left (the tank stays on the field).
    let out = std::env::var("BT_OUT").ok().and_then(|v| v.parse::<f32>().ok());
    if let Some(s) =
        out.filter(|_| *state.get() == Screen::Stage && shot.t > shot.at - 0.5).and_then(|w| session.slots[1].as_mut().map(|s| (s, w)))
    {
        s.0.out = true;
        s.0.out_wait = s.1;
    }
    if *state.get() == Screen::Stage && shot.t > shot.at - 0.9 && std::env::var("BT_PAUSE").is_ok() {
        paused.0 = true;
    }
    // `BT_FRESH=1`: a new player's progress (shown only, not saved), e.g. PLAY before BOOT CAMP.
    if std::env::var("BT_FRESH").is_ok() && *progress != crate::game::progress::Progress::default() {
        *progress = crate::game::progress::Progress::default();
    }
    if shot.stage == 0 && shot.city == 0 && shot.drill == 0 && shot.boss == 0 && *state.get() == Screen::Title {
        match std::env::var("BT_SCREEN").as_deref() {
            Ok("settings") => next.set(Screen::Settings),
            Ok("controls") => next.set(Screen::Controls),
            Ok("hiscores") => next.set(Screen::HiScores),
            Ok("lan") => next.set(Screen::Lan),
            Ok("bunker") => next.set(Screen::Bunker),
            Ok("touchlan") if session.players() == 0 => {
                let pad = commands.spawn((Gamepad::default(), crate::input::TouchControls)).id();
                session.slots[0] = Some(Slot::new(Device::Pad(pad)));
            }
            Ok("joined") if session.players() == 0 => session.slots[0] = Some(Slot::new(Device::KeysLeft)),
            Ok("joined2") if session.players() == 0 => session.slots = keys(),
            Ok("stages") if session.players() == 0 => {
                // Shown only, not saved.
                session.slots = keys();
                progress.classic = 9;
                next.set(Screen::StageSelect);
            }
            Ok("unlocks") if session.players() == 0 => {
                // A made-up run's unlocks, shown only (not saved).
                session.slots = keys();
                let news = ["first_blood", "stage_1", "flawless", "city_3", "kills_100", "own_goal", "treasure_hunter"];
                rec.done.extend(news);
                rec.news = news.to_vec();
                next.set(Screen::Unlocks);
            }
            Ok("achievements") => {
                // Shown only, not saved: nothing is marked for the host.
                rec.done.extend(["first_blood", "stage_1", "flawless", "own_goal", "city_1", "digger", "kills_100", "streak_10"]);
                rec.steps.extend([("kills_100", 64), ("kills_1000", 64), ("kills_5000", 64), ("wallbreaker", 12)]);
                next.set(Screen::Achievements);
            }
            Ok("play") if session.players() == 0 => {
                session.slots = keys();
                next.set(Screen::Play);
            }
            Ok("versus") if session.players() == 0 => {
                session.slots = keys();
                session.mode = Mode::Versus;
                for (i, slot) in session.slots.iter_mut().flatten().enumerate() {
                    slot.frags = 4 - 2 * i as u32;
                }
                commands.insert_resource(crate::game::versus::Match {
                    wins: [2, 1],
                    round: 3,
                    last: Some(0),
                    ..crate::game::versus::Match::new(0, 20, 5)
                });
                next.set(Screen::VersusResults);
            }
            Ok(s @ ("versussetup" | "draft")) if session.players() == 0 => {
                session.slots = keys();
                session.mode = Mode::Versus;
                commands.insert_resource(crate::game::versus::Match::new(0, 20, 3));
                next.set(if s == "draft" { Screen::Draft } else { Screen::VersusSetup });
            }
            Ok("city") if session.players() == 0 => {
                session.slots = keys();
                next.set(Screen::CityMap);
            }
            Ok(s @ ("results" | "gameover" | "cityresults" | "citylost" | "finale" | "board")) if session.players() == 0 => {
                session.slots = keys();
                for (i, slot) in session.slots.iter_mut().flatten().enumerate() {
                    slot.kills = [7 - 3 * i as u32, 4, 2, 1 + i as u32];
                    slot.score = 12_340 + 2_210 * i as u32;
                }
                let won = !matches!(s, "gameover" | "citylost");
                let city = matches!(s, "cityresults" | "board" | "citylost" | "finale");
                if city {
                    session.mode = Mode::City;
                }
                session.stage = match s {
                    "citylost" => 9,
                    "finale" => crate::rules::CITY_DISTRICTS,
                    _ => 4,
                };
                session.bonus = 1_610;
                if city {
                    session.report = crate::game::city::Report {
                        frozen: true,
                        destroyed: 94,
                        progress: 99,
                        secrets: 2,
                        lost: 3,
                        boss_hp: Some(if won { 0 } else { 6 }),
                        big: [20, 3, u32::from(won)],
                    };
                }
                session.log = vec![StageLog {
                    stage: session.stage,
                    tenths: if s == "finale" { 3_428 } else { 1_017 },
                    won,
                    kills: vec![[7, 4, 2, 1], [4, 4, 2, 2]],
                    pickups: vec![1, 0],
                    big: if city { vec![[14, 2, 1], [6, 1, 0]] } else { vec![] },
                }];
                // `board`: the name entry only; nothing is sent, since the smoke run presses nothing.
                next.set(match s {
                    "board" => Screen::Board,
                    _ if won => Screen::Results,
                    _ => Screen::GameOver,
                });
            }
            _ => {}
        }
    }
    let Some(path) = shot.path.clone() else { return };
    if shot.t > shot.at && !shot.taken {
        shot.taken = true;
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path));
    }
    if shot.t > shot.at + 1.5 {
        info!("smoke: {:.0} fps average", shot.frames as f32 / shot.t);
        exit.write(AppExit::Success);
    }
}

/// LAN smoke, two copies and no player: `BT_LAN=host` / `BT_LAN=join` opens LAN CO-OP and hosts / joins the first
/// game heard; `BT_LAN_BOT=1` plays made-up input (`BT_LAN_VERSUS=1`: picks VERSUS on PLAY); `BT_LAN_SECS=n` quits n seconds after linking; `BT_DESYNC=t` (on
/// the joiner) nudges a tank at tick t to test the resync. Each copy logs `lan: tick <t> hash <h>` lines to compare.
pub fn lan_plugin(app: &mut App) {
    if std::env::var("BT_LAN").is_ok() {
        app.add_systems(Update, lan_auto);
    }
}

fn env_num(k: &str) -> Option<u64> {
    std::env::var(k).ok()?.parse().ok()
}

fn lan_auto(
    state: Res<State<Screen>>,
    mut next: ResMut<NextState<Screen>>,
    mut net: ResMut<crate::net::Net>,
    mut linked_at: Local<Option<std::time::Instant>>,
    mut exit: MessageWriter<AppExit>,
) {
    let host = std::env::var("BT_LAN").as_deref() == Ok("host");
    if let Some(t) = *linked_at {
        if env_num("BT_LAN_SECS").is_some_and(|s| t.elapsed().as_secs() >= s) {
            info!("lan: smoke done");
            exit.write(AppExit::Success);
        }
        return;
    }
    if net.linked() {
        *linked_at = Some(std::time::Instant::now());
        return;
    }
    match state.get() {
        Screen::Title => next.set(Screen::Lan),
        Screen::Lan if host && !net.hosting() => net.host(),
        // The host's copy may still hold the beacon port for a moment at start-up: keep trying.
        Screen::Lan if !host && net.finder.is_none() => net.listen(),
        Screen::Lan if !host && !net.joining() && net.finder.as_ref().is_some_and(|f| !f.found.is_empty()) => net.join(0),
        _ => {}
    }
}

fn lan_env(k: &'static str) -> bool {
    static SEEN: std::sync::Mutex<Vec<(&str, bool)>> = std::sync::Mutex::new(Vec::new());
    let mut seen = SEEN.lock().unwrap();
    if let Some(&(_, v)) = seen.iter().find(|(n, _)| *n == k) {
        return v;
    }
    let v = std::env::var(k).is_ok();
    seen.push((k, v));
    v
}

/// The LAN smoke logs hashes.
pub fn lan_log() -> bool {
    lan_env("BT_LAN")
}

/// `BT_LAN_BOT`: made-up input for player `me`, one call per frame. A every 1.5 s (joins, starts, moves on), a new
/// heading every half second, mostly upwards, and fire half the time but only facing up, so it doesn't shoot its own
/// base and the stages last. Never Start, so it doesn't pause. With `BT_LAN_VERSUS=1` it steers right on PLAY, to
/// the VERSUS card.
pub fn lan_bot(me: Option<u8>, screen: Screen) -> Option<crate::input::Intent> {
    use std::sync::atomic::{AtomicU32, Ordering};
    if !lan_env("BT_LAN_BOT") {
        return None;
    }
    static FRAME: AtomicU32 = AtomicU32::new(0);
    let n = FRAME.fetch_add(1, Ordering::Relaxed);
    let mut rng = crate::rng::Rng::new((n / 30) as u64 * 31 + me? as u64 + 1);
    use crate::geom::Dir;
    let dir = rng.chance(0.8).then(|| rng.pick(&[Dir::Up, Dir::Up, Dir::Left, Dir::Right, Dir::Down]));
    let up = dir == Some(Dir::Up);
    Some(crate::input::Intent {
        dir,
        fire: up && n % 40 < 20,
        fire_pressed: up && n.is_multiple_of(40),
        confirm: n % 90 == 45,
        nav: (screen == Screen::Play && lan_env("BT_LAN_VERSUS") && n % 90 < 40).then_some(Dir::Right),
        ..default()
    })
}

/// `BT_LAN_DUMP=<dir>`: at each hash tick write this machine's stage as text to `<dir>/<me>-<tick>.txt` (entities in
/// spawn order), to diff the two machines after a mismatch.
pub fn lan_dump(world: &mut World, me: u8, tick: u32) {
    use crate::game::*;
    use std::fmt::Write;
    let Ok(dir) = std::env::var("BT_LAN_DUMP") else { return };
    let screen = *world.resource::<State<Screen>>().get();
    let mut out = format!(
        "rng {:x} {screen:?} paused {}
",
        world.resource::<crate::rng::Rng>().0,
        world.resource::<Paused>().0
    );
    if let Some(r) = world.get_resource::<StageRun>() {
        _ = writeln!(out, "run {:?} {} {} {:?} {:?}", r.phase, r.timer, r.clock, r.frozen, r.shovel);
    }
    if let Some(a) = world.get_resource::<versus::Armies>() {
        for s in &a.sides {
            _ = writeln!(out, "army {} {} {}", s.next, s.timer, s.point);
        }
    }
    let mut q = world.query::<(
        &NetId,
        Option<&Transform>,
        Option<&Tank>,
        Option<&Gun>,
        Option<&Enemy>,
        Option<&Bullet>,
        Option<&Spawning>,
        Option<&Shield>,
    )>();
    let mut rows: Vec<_> = q.iter(world).collect();
    rows.sort_by_key(|r| *r.0);
    for (id, tf, tank, gun, en, b, sp, sh) in rows {
        _ = write!(out, "{} {:?}", id.0, tf.map(|t| t.translation.xy()));
        if let Some(t) = tank {
            _ = write!(out, " tank {:?} {:?} {:?} {} {}", t.team, t.dir, t.want, t.blocked, t.slide);
        }
        if let Some(g) = gun {
            _ = write!(out, " gun {} {}", g.trigger, g.cooldown);
        }
        if let Some(e) = en {
            _ = write!(out, " ai {:?} {} {} {}", e.kind, e.hp, e.turn_in, e.fire_in);
        }
        if let Some(b) = b {
            _ = write!(out, " bullet {:?} {:?}", b.team, b.dir);
        }
        _ = writeln!(out, " sp {:?} sh {:?}", sp.map(|s| s.0), sh.map(|s| s.0));
    }
    _ = std::fs::write(format!("{dir}/{me}-{tick}.txt"), out);
}

/// `BT_DESYNC=<tick>` on the joiner: shift player 1's tank a little before that tick, as a desync would.
pub fn lan_nudge(world: &mut World, me: u8, tick: u32) {
    if me != 1 || env_num("BT_DESYNC") != Some(tick as u64) {
        return;
    }
    let mut q = world.query::<(&crate::game::Tank, &mut Transform)>();
    if let Some((_, mut tf)) = q.iter_mut(world).find(|(t, _)| t.team == crate::game::Team::Player(0)) {
        tf.translation.x += 0.5;
        warn!("lan: nudged player 1 at tick {tick} (BT_DESYNC)");
    }
}
