//! Trailer staging (dev only, with `BT_SHOT` / `BT_REC`): scenes for a promo video, played by no one.
//! - `BT_PILOT=1`: the keyboard players drive themselves (`bot::steer`): in VERSUS like the CPU opponent, elsewhere
//!   they shoot lined-up enemies and head for the nearest one (classic: the ones near the base, else a guard spot by
//!   it; City Run: else on up the street). Mortal, so they look ahead (`guard`): when what they meant to do runs into
//!   a shell or a boss's lit band within `LOOK` s, they stand, sidestep or shoot the shell down instead. They never fire at the partner or their own base. They line up from
//!   `STANDOFF` back; at a boss they `duel` (player 1 its column, player 2 its row, or whichever line is nearer) and
//!   back off when it comes too close (`CLOSE`), and hold each heading a moment (about-turns
//!   longer), so they don't spin on the spot. The enemies' side is staged too (`fair_fire`): no shot at a pilot from
//!   closer than `FAIR`, so every shell is one a good player could dodge or shoot down.
//!   `BT_PILOT_LOG=1` logs each turn and whether a dodge or the steering asked for it.
//! - `BT_LEVEL=<n>`: players' star level when their tanks appear.
//! - `BT_BOSS_HP=<fraction>`: a boss or mini-boss starts with that share of its HP (the kill shot scene).
//! - `BT_BOSS_MID=1`: the district boss enters in the middle of the view (open ground nearest it), not at the top,
//!   and patrols the middle half from side to side.
//! - `BT_GRENADE=<secs>`: a grenade drops on player 1 after that much play.
//! - `BT_NO_CLEAR=1`: no STAGE / DISTRICT CLEAR banner (`ui::screens`), for a kill mid-trailer.
//! - `BT_VIEW_START=<units>`: City Run starts that far up, the tanks moved to the view's bottom.
//!
//! Never on in a normal run; nothing here is in the LAN lockstep.

use super::bot::{Brain, Hold, steer};
use super::*;
use crate::terrain::Terrain;

/// How far the pilot looks for enemies to hunt.
const HUNT: f32 = 160.0;
/// How far back along the line the pilot stays from what it shoots.
const STANDOFF: f32 = 96.0;
/// Seconds the pilot keeps a heading before it turns again, whatever asks for the turn; twice that before turning
/// right round (quick about-turns read as a glitch on video).
const TURN_HOLD: f32 = 0.3;
/// Seconds a goal is kept: picked afresh every frame it followed the enemy it lines up on to and fro, and the tank
/// reversed on the spot.
const GOAL_HOLD: f32 = 0.6;

/// A boss's lit band: a row (`true`) or a column, through `at` (its centre).
pub type Band = (bool, f32);

/// A shell that may hit the pilot: centre, heading, speed.
pub type Shell = (Vec2, Dir, f32);

/// Seconds the pilot looks ahead for shells and lit bands, and its step through them.
const LOOK: f32 = 1.0;
const TICK: f32 = 1.0 / 30.0;
/// A lit band turns deadly this soon (its barrage is on the way): be out by then.
const BAND_SOON: f32 = 0.2;

/// How a tank at `pos` fares driving `go` (`None`: stand) for `LOOK` s, then `then` once `go` has taken it out of
/// the lit bands across its way it started in, moving only where `free(centre)`: the moment
/// a shell would hit it, if one does (`LOOK` if it ends still in a shell's lane ahead of it), and how many steps it
/// spends in a lit band after `BAND_SOON`, and how close a shell came (a near miss looks lucky, not skilled).
fn fare(
    pos: Vec2,
    size: f32,
    (go, then): (Option<Dir>, Option<Dir>),
    shells: &[Shell],
    bands: &[Band],
    free: &impl Fn(Vec2) -> bool,
) -> (Option<f32>, u32, f32) {
    let band = super::boss::BAND / 2.0 + size / 2.0 + 1.0;
    let near = size / 2.0 + 2.0 + 2.0; // shell half-size + a little room
    let (mut at, mut banded, mut closest, mut leg) = (pos, 0, f32::MAX, go);
    let in_band = |at: Vec2, row: Option<bool>| {
        bands.iter().any(|&(r, c)| row.is_none_or(|w| w == r) && ((if r { at.y } else { at.x }) - c).abs() < band)
    };
    let crossing = go.is_some_and(|d| in_band(pos, Some(d.is_vertical())));
    for i in 0..=(LOOK / TICK) as usize {
        let t = i as f32 * TICK;
        if let Some(d) = leg.filter(|_| i > 0) {
            let next = at + d.vec() * rules::PLAYER_SPEED * TICK;
            if free(next) {
                at = next;
            }
            // A vertical leg crosses rows: once out of the lit ones it started in, the second leg.
            if leg == go && crossing && !in_band(at, Some(d.is_vertical())) {
                leg = then;
            }
        }
        let gap = shells.iter().map(|&(b, d, v)| (b + d.vec() * v * t - at).abs().max_element() - near).fold(f32::MAX, f32::min);
        if gap < 0.0 {
            return (Some(t), banded, 0.0);
        }
        closest = closest.min(gap);
        if t >= BAND_SOON && in_band(at, None) {
            banded += 1;
        }
    }
    // Still in a shell's lane ahead of it at the end (fleeing down its line, say): it hits later.
    let caught = shells.iter().any(|&(b, d, v)| {
        let s = b + d.vec() * v * LOOK;
        let rel = at - s;
        rel.dot(d.vec()) > -near && (if d.is_vertical() { rel.x } else { rel.y }).abs() < near
    });
    (caught.then_some(LOOK), banded, closest)
}

/// The pilot's guard: `None` while its wish (`wish`: a heading, or `None` to stand) keeps it clear of every shell
/// (`shells`) and lit band (`bands`) for the next `LOOK` s; else, of standing, the four ways and the two-leg ways (one
/// way, then a right angle: out of two lit bands crossing on it), the one that does best: no hit (or the latest), then the least time in a lit band, then the least turning from `facing`. Driving at
/// a shell head-on with the gun free shoots it down, so that shell doesn't count. Gives the heading and whether to
/// fire. A plan this short sees the barrage, the sentries' volleys and the marked lines alike, and picks a
/// sidestep only when it is needed.
pub fn guard(
    (pos, facing, size): (Vec2, Dir, f32),
    wish: Option<Dir>,
    shells: &[Shell],
    bands: &[Band],
    gun_free: bool,
    free: impl Fn(Vec2) -> bool,
) -> Option<(Option<Dir>, bool)> {
    let met = |go: Option<Dir>, &(b, d, _): &Shell| {
        let rel = b - pos;
        let beside = if d.is_vertical() { rel.x } else { rel.y };
        gun_free && go.is_some_and(|g| g.vec() == -d.vec() && rel.dot(g.vec()) > 12.0) && beside.abs() <= 4.0
    };
    let cost = |(go, then): (Option<Dir>, Option<Dir>)| {
        let live: Vec<Shell> = shells.iter().copied().filter(|s| !met(go, s)).collect();
        let (hit, banded, closest) = fare(pos, size, (go, then), &live, bands, &free);
        let turn = match go {
            _ if go == wish => 0.0,
            None => 1.0,
            Some(d) if d == facing => 1.5,
            Some(d) if d.vec() == -facing.vec() => 4.0,
            Some(_) => 2.5,
        };
        let close_call = (8.0 - closest).max(0.0) * 0.5;
        hit.map_or(0.0, |t| 1000.0 + (LOOK - t) * 100.0) + banded as f32 * 10.0 + close_call + turn + if then == go { 0.0 } else { 0.5 }
    };
    if cost((wish, wish)) < 1.0 {
        // Safe only because it shoots a shell down on the way: fire.
        return shells.iter().any(|s| met(wish, s)).then_some((wish, true));
    }
    let plans = std::iter::once((None, None)).chain(Dir::ALL.into_iter().flat_map(|d| {
        let side = if d.is_vertical() { [Dir::Left, Dir::Right] } else { [Dir::Up, Dir::Down] };
        [(Some(d), Some(d)), (Some(d), Some(side[0])), (Some(d), Some(side[1]))]
    }));
    let best = plans.min_by(|&a, &b| cost(a).total_cmp(&cost(b))).and_then(|p| p.0);
    Some((best, shells.iter().any(|s| met(best, s))))
}

/// Closest an enemy shell may start from a pilot it would hit: further off, the pilot sees it coming and dodges or
/// shoots it down; closer, nobody could (the choreography: the enemies fight hard but fair, nothing is spared).
const FAIR: f32 = 80.0;

/// Would a shell leaving `from` (a shooter `half` wide) heading `d` hit one of `pilots` (centre, size) within `FAIR`?
pub fn unfair(from: Vec2, d: Dir, half: f32, pilots: &[(Vec2, f32)]) -> bool {
    pilots.iter().any(|&(p, size)| {
        let rel = p - from;
        let along = rel.dot(d.vec());
        along > 0.0 && along < FAIR + half + size / 2.0 && (if d.is_vertical() { rel.x } else { rel.y }).abs() < size / 2.0 + 4.0
    })
}

/// Enemies hold a shot that would hit a pilot point-blank (`unfair`), a sentry its four-way volley. With
/// `BT_BOSS_MID` the boss patrols the middle, left and right across the field (`patrol`), instead of chasing.
fn fair_fire(
    terrain: Res<Terrain>,
    mut foes: Query<(&Transform, &mut Tank, &mut Gun, &mut Enemy)>,
    players: Query<(&Transform, &Tank), Without<Enemy>>,
) {
    let pilots: Vec<(Vec2, f32)> =
        players.iter().filter(|(_, t)| matches!(t.team, Team::Player(_))).map(|(tf, t)| (tf.translation.xy(), t.size)).collect();
    let mid = std::env::var_os("BT_BOSS_MID").is_some();
    for (tf, mut tank, mut gun, mut ai) in &mut foes {
        let at = tf.translation.xy();
        if mid && ai.rank == Rank::Boss {
            let heading = if matches!(tank.dir, Dir::Left | Dir::Right) { tank.dir } else { Dir::Right };
            tank.want = Some(patrol(at.x, heading, tank.blocked, terrain.width()));
        }
        if ai.rank == Rank::Sentry {
            if ai.fire_in <= 0.1 && Dir::ALL.iter().any(|&d| unfair(at, d, tank.size / 2.0, &pilots)) {
                ai.fire_in = 0.1;
            }
        } else if gun.trigger && unfair(at, tank.dir, tank.size / 2.0, &pilots) {
            gun.trigger = false;
        }
    }
}

/// The way a patrolling boss at `x` drives: on along `heading` (left or right), round at the middle half's edges
/// or when `blocked`.
fn patrol(x: f32, heading: Dir, blocked: bool, width: f32) -> Dir {
    let turn = blocked || (heading == Dir::Right && x > width * 0.75) || (heading == Dir::Left && x < width * 0.25);
    match (heading, turn) {
        (Dir::Left, false) | (Dir::Right, true) => Dir::Left,
        _ => Dir::Right,
    }
}

/// A boss or mini-boss closer than this (gap between their sides) sends the pilot off, until `CLEAR`: up close its
/// barrage starts on top of the tank, and hugging it looked like body-blocking (owner).
const CLOSE: f32 = 40.0;
const CLEAR: f32 = 64.0;

/// The gap to the nearest enemy bigger than the pilot (`size`) and the way away from it along their wider
/// separation, if any is that big.
fn big_foe(pos: Vec2, size: f32, enemies: &[Vec2], sizes: &[f32]) -> Option<(f32, Dir)> {
    enemies
        .iter()
        .zip(sizes)
        .filter(|&(_, &s)| s > size)
        .map(|(&e, &s)| {
            let d = pos - e;
            let away = if d.x.abs() > d.y.abs() {
                if d.x > 0.0 { Dir::Right } else { Dir::Left }
            } else if d.y > 0.0 {
                Dir::Up
            } else {
                Dir::Down
            };
            (d.abs().max_element() - (s + size) / 2.0, away)
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
}

/// Would a shell from `pos` heading `d` fly into something within `half` of its line at `at`?
fn on_line(pos: Vec2, d: Dir, at: Vec2, half: f32) -> bool {
    let rel = at - pos;
    rel.dot(d.vec()) > 0.0 && (if d.is_vertical() { rel.x } else { rel.y }).abs() < half
}

fn env_f32(k: &str) -> Option<f32> {
    std::env::var(k).ok()?.parse().ok()
}

pub fn plugin(app: &mut App) {
    if std::env::var_os("BT_SHOT").is_none() && std::env::var_os("BT_REC").is_none() {
        return;
    }
    if std::env::var_os("BT_PILOT").is_some() {
        app.add_systems(PreUpdate, pilot.after(crate::input::gather));
        app.add_systems(Update, fair_fire.in_set(Sim).after(super::enemy::think).before(super::boss::act));
    }
    app.add_systems(Update, stage_props.run_if(in_state(Screen::Stage)));
}

/// Where the pilot goes when nothing is in line: a spot lined up (player 1: the same column, or row if that is nearer;
/// player 2: the other one) with the nearest enemy it could shoot from there (`shootable(from, at)`); classic hunts only enemies near the base,
/// else guards beside it; elsewhere, with nothing to hunt, on up past the view's top.
pub fn pilot_goal(
    mode: Mode,
    me: usize,
    pos: Vec2,
    enemies: &[Vec2],
    base: Vec2,
    view_top: f32,
    shootable: impl Fn(Vec2, Vec2) -> bool,
) -> Vec2 {
    // Same column (or row), but kept `STANDOFF` back along it: driving up to a boss's face got the tank killed.
    let back = |me: f32, them: f32| if me >= them { me.max(them + STANDOFF) } else { me.min(them - STANDOFF) };
    // Player 1 takes the nearer line, player 2 the other one if it can shoot from there: a crossfire, and neither
    // stands in the other's line of fire (player 2 never fired from behind player 1).
    let line_up = |e: Vec2, column: bool| if column { Vec2::new(e.x, back(pos.y, e.y)) } else { Vec2::new(back(pos.x, e.x), e.y) };
    let from = if mode == Mode::Classic { base } else { pos };
    let mut near: Vec<Vec2> = enemies.iter().copied().filter(|e| e.distance(from) < HUNT).collect();
    near.sort_by(|a, b| a.distance(from).total_cmp(&b.distance(from)));
    let spots = near.into_iter().flat_map(|e| {
        let nearer = (e.x - pos.x).abs() < (e.y - pos.y).abs();
        let first = nearer != (me == 1);
        [(line_up(e, first), e), (line_up(e, !first), e)]
    });
    match spots.into_iter().find(|&(spot, e)| shootable(spot, e)) {
        Some((spot, _)) => spot,
        None if mode == Mode::Classic => base + Vec2::new(if me == 0 { -32.0 } else { 32.0 }, 24.0),
        None => Vec2::new(pos.x, view_top + 24.0),
    }
}

/// What a pilot remembers between frames.
#[derive(Default)]
struct Mind {
    brain: Brain,
    turn: Hold,
    /// The goal it keeps for `GOAL_HOLD` s, and how long it has left.
    goal: Option<(Vec2, f32)>,
    /// `BT_PILOT_LOG`: what it saw last frame (logged if the tank is gone) and its heading with who chose it.
    seen: Option<String>,
    heading: Option<(Dir, &'static str)>,
    /// Backing off from a boss that came within `CLOSE`, this way, until `CLEAR`.
    retreat: Option<Dir>,
    /// `duel`: sliding back into line with the boss.
    aligning: bool,
}

fn pilot(
    time: Res<Time>,
    screen: Res<State<Screen>>,
    session: Res<Session>,
    paused: Res<Paused>,
    run: Option<Res<StageRun>>,
    terrain: Option<Res<Terrain>>,
    view: Res<View>,
    tanks: Query<(&Transform, &Tank), Without<Spawning>>,
    guns: Query<(&Tank, &Gun)>,
    bosses: Query<(&Transform, &Enemy)>,
    bullets: Query<(&Bullet, &Transform)>,
    mut devices: ResMut<DeviceIntents>,
    mut minds: Local<[Mind; 2]>,
) {
    let (Some(run), Some(ter)) = (run, terrain) else { return };
    if *screen.get() != Screen::Stage || run.phase != Phase::Play || paused.0 {
        *minds = Default::default();
        return;
    }
    let dt = time.delta_secs();
    let versus = session.mode == Mode::Versus;
    let (enemies, sizes): (Vec<Vec2>, Vec<f32>) =
        tanks.iter().filter(|(_, t)| t.team == Team::Enemy).map(|(tf, t)| (tf.translation.xy(), t.size)).unzip();
    let kit = rules::boss_kit(session.stage);
    let bands: Vec<Band> = bosses
        .iter()
        .filter(|(_, e)| e.rank == Rank::Boss)
        .filter(|(_, e)| super::boss::glow(e.skill, rules::boss_barrage_gap(session.stage, kit.rage && e.phase >= 3), kit.echo).is_some())
        .flat_map(|(tf, e)| [Some(tf.translation.xy()), e.mark].into_iter().flatten().flat_map(|m| [(true, m.y), (false, m.x)]))
        .collect();
    let base = Vec2::new(ter.width() / 2.0, 8.0);
    for (p, slot) in session.slots.iter().enumerate() {
        let mind = &mut minds[p];
        let Some(device) = slot.as_ref().map(|s| s.device).filter(|d| matches!(d, Device::KeysLeft | Device::KeysRight)) else { continue };
        let Some((pos, dir, size)) =
            tanks.iter().find(|(_, t)| t.team == Team::Player(p)).map(|(tf, t)| (tf.translation.xy(), t.dir, t.size))
        else {
            // Gone since the last frame: lost. With `BT_PILOT_LOG`, what it saw then.
            if let Some(seen) = mind.seen.take() {
                info!("pilot {p} lost: {seen}");
            }
            mind.heading = None;
            continue;
        };
        let me = Team::Player(p);
        let shells: Vec<Shell> = bullets
            .iter()
            .filter(|(b, _)| super::combat::opposing(b.team, me, versus))
            .map(|(b, tf)| (tf.translation.xy(), b.dir, b.speed))
            .filter(|(b, ..)| b.distance(pos) < LOOK * rules::FAST_BULLET + size)
            .collect();
        let in_flight = bullets.iter().filter(|(b, _)| b.team == me).count();
        let gun_free = guns.iter().any(|(t, g)| t.team == me && in_flight < g.stats.max_bullets);
        let others: Vec<Rect> = tanks
            .iter()
            .filter(|(_, t)| t.team != me)
            .map(|(tf, t)| crate::geom::rect_at(tf.translation.xy(), t.size))
            .filter(|r| r.center().distance(pos) < 64.0)
            .collect();
        let free = |at: Vec2| {
            let r = crate::geom::rect_at(at, size);
            !ter.blocks_tank(r) && r.min.y >= view.bottom && r.max.y <= view.top() && !others.iter().any(|o| crate::geom::overlaps(*o, r))
        };
        let partner = tanks.iter().find(|(_, t)| t.team == Team::Player(1 - p)).map(|(tf, _)| tf.translation.xy());
        // The partner only spoils a shot when it stands nearer than the enemy it is aimed at (one past the boss is safe).
        let first_foe = |d: Dir| {
            enemies
                .iter()
                .zip(&sizes)
                .filter(|&(e, s)| on_line(pos, d, *e, s / 2.0 + 2.0))
                .map(|(e, _)| (*e - pos).dot(d.vec()))
                .fold(f32::MAX, f32::min)
        };
        let safe = |d: Dir| {
            !partner.is_some_and(|f| on_line(pos, d, f, 10.0) && (f - pos).dot(d.vec()) < first_foe(d))
                && (versus || !on_line(pos, d, base, 20.0))
        };
        let mut it = if versus {
            super::bot::drive(&mut mind.brain, dt, p, &run, &ter, &tanks)
        } else {
            let mut targets: Vec<(Vec2, f32)> = enemies
                .iter()
                .zip(&sizes)
                .filter(|(e, _)| e.distance(pos) < HUNT * 1.5)
                .map(|(&e, &s)| (e, (s / 2.0 - 2.0).max(super::bot::SLACK)))
                .collect();
            targets.sort_by(|a, b| a.0.distance(pos).total_cmp(&b.0.distance(pos)));
            let goal = match mind.goal {
                Some((g, left)) if left > 0.0 => g,
                _ => pilot_goal(session.mode, p, pos, &enemies, base, view.top(), |from, at| super::bot::clear_shot(&ter, from, at))
                    .clamp(Vec2::new(8.0, view.bottom + 8.0), Vec2::new(ter.width() - 8.0, f32::MAX)),
            };
            mind.goal = Some((goal, mind.goal.filter(|g| g.1 > 0.0).map_or(GOAL_HOLD, |g| g.1) - dt));
            let big = big_foe(pos, size, &enemies, &sizes);
            mind.retreat = match (mind.retreat, big) {
                (Some(d), Some((gap, _))) if gap < CLEAR && free(pos + d.vec() * 2.0) => Some(d),
                (None, Some((gap, away))) if gap < CLOSE => {
                    let side = if away.is_vertical() { [Dir::Left, Dir::Right] } else { [Dir::Up, Dir::Down] };
                    [away, side[0], side[1]].into_iter().find(|d| free(pos + d.vec() * 2.0))
                }
                _ => None,
            };
            let boss =
                enemies.iter().zip(&sizes).filter(|&(_, &s)| s > size).min_by(|a, b| a.0.distance(pos).total_cmp(&b.0.distance(pos)));
            match (mind.retreat, boss) {
                (Some(d), _) => Intent { dir: Some(d), ..default() },
                (None, Some((&b, &bs))) if b.distance(pos) < HUNT * 1.5 => {
                    let (d, fire) = duel((pos, dir), p, (b, bs), &mut mind.aligning, |d| free(pos + d.vec() * 2.0));
                    Intent { dir: d, fire: fire && safe(dir), ..default() }
                }
                _ => steer(&mut mind.brain, dt, (pos, dir, size), &targets, goal, &ter, safe),
            }
        };
        if let Some(want) = it.dir {
            let about = want.vec() == -dir.vec();
            let d = mind.turn.keep(want, dt, if about { 2.0 * TURN_HOLD } else { TURN_HOLD });
            if d != want {
                it.fire &= dir == d;
            }
            it.dir = Some(d);
        }
        // A dodge can't wait for the turn hold.
        let dodge = guard((pos, dir, size), it.dir, &shells, &bands, gun_free, free);
        if let Some((go, fire)) = dodge {
            it.dir = go;
            it.fire = fire && go == Some(dir) && go.is_some_and(safe);
            if let Some(d) = go {
                mind.turn.keep(d, 0.0, 0.0);
            }
        }
        if std::env::var_os("BT_PILOT_LOG").is_some() {
            let near: Vec<String> = shells
                .iter()
                .filter(|s| s.0.distance(pos) < 40.0)
                .map(|(b, d, v)| format!("{:.0},{:.0} {d:?} {v:.0}", b.x - pos.x, b.y - pos.y))
                .collect();
            mind.seen = Some(format!("at {pos:.0} {dir:?} doing {:?} fire {} {dodge:?} shells {near:?} bands {bands:?}", it.dir, it.fire));
        }
        // A turn the tank really made (a wish it can't turn to yet isn't one), and who asked for it last frame.
        if let Some((was, why)) = mind.heading
            && was != dir
            && std::env::var_os("BT_PILOT_LOG").is_some()
        {
            info!(
                "pilot {p} turn {was:?} -> {dir:?} ({why}) at {pos:.0} retreat {:?} aligning {} big {:?}",
                mind.retreat,
                mind.aligning,
                big_foe(pos, size, &enemies, &sizes)
            );
        }
        mind.heading = Some((dir, if dodge.is_some() { "dodge" } else { "steer" }));
        devices.0.retain(|(d, _)| *d != device);
        devices.0.push((device, it));
    }
}

/// A boss fight, kept simple: player 1 holds the boss's column, player 2 its row (a crossfire), from wherever it
/// stands along it; a pilot much nearer the other line takes that one. Drifted off the line by more than its slack (half the boss, less a shell): slide back to its
/// centre, then turn to it and fire. `open(d)`: room that way. Gives the heading (`None`: hold) and whether to fire.
fn duel(
    (pos, facing): (Vec2, Dir),
    me: usize,
    (boss, size): (Vec2, f32),
    aligning: &mut bool,
    open: impl Fn(Dir) -> bool,
) -> (Option<Dir>, bool) {
    let rel = boss - pos;
    // Own line first (a crossfire), but not one that runs through the boss: under it, sliding into its row meant
    // driving at it, and the retreat drove straight back (a shuttle).
    let (along, across) = (rel.y.abs(), rel.x.abs());
    let column = if me == 0 { along > across / 2.0 } else { along > across * 2.0 };
    let off = if column { rel.x } else { rel.y };
    if off.abs() > size / 2.0 - 2.0 {
        *aligning = true;
    } else if off.abs() < 2.0 {
        *aligning = false;
    }
    let slide = match (column, off > 0.0) {
        (true, true) => Dir::Right,
        (true, false) => Dir::Left,
        (false, true) => Dir::Up,
        (false, false) => Dir::Down,
    };
    if *aligning && open(slide) {
        return (Some(slide), false);
    }
    let face = match (column, if column { rel.y } else { rel.x } > 0.0) {
        (true, true) => Dir::Up,
        (true, false) => Dir::Down,
        (false, true) => Dir::Right,
        (false, false) => Dir::Left,
    };
    (Some(face).filter(|&f| f != facing), facing == face)
}

/// The open spot for a tank `size` wide nearest `at`, on the 8-unit grid within three cells.
fn open_spot(at: Vec2, open: impl Fn(Vec2) -> bool) -> Option<Vec2> {
    let mut spots: Vec<Vec2> = (-3..=3).flat_map(|x| (-3..=3).map(move |y| at + Vec2::new(x as f32, y as f32) * 8.0)).collect();
    spots.sort_by(|a, b| a.distance(at).total_cmp(&b.distance(at)));
    spots.into_iter().find(|&s| open(s))
}

/// The staging knobs that act on a live stage (see the module doc).
fn stage_props(
    mut commands: Commands,
    mut session: ResMut<Session>,
    run: Res<StageRun>,
    mut view: ResMut<View>,
    terrain: Res<Terrain>,
    mut tanks: Query<(Ref<Tank>, &mut Gun, &mut Transform), Without<Enemy>>,
    mut new_enemies: Query<(&mut Enemy, &Tank, &mut Transform), Added<Enemy>>,
    mut grenade: Local<bool>,
    mut moved: Local<bool>,
) {
    let level = env_f32("BT_LEVEL").map(|l| (l as u8).min(rules::MAX_LEVEL));
    let start = env_f32("BT_VIEW_START").filter(|_| !*moved && session.mode == Mode::City);
    if let Some(v) = start {
        view.bottom = v;
    }
    for (tank, mut gun, mut tf) in tanks.iter_mut().filter(|(t, ..)| t.is_added()) {
        let Team::Player(i) = tank.team else { continue };
        if let (Some(l), Some(s)) = (level, session.slots[i].as_mut()) {
            s.level = l;
            gun.stats = rules::player_gun(l);
        }
        if start.is_some() {
            let at = super::stage::respawn_point(super::stage::PLAYER_SPAWNS[i], view.bottom, &terrain, None);
            tf.translation = at.extend(tf.translation.z);
            *moved = true;
        }
    }
    if let Some(f) = env_f32("BT_BOSS_HP") {
        for (mut e, ..) in new_enemies.iter_mut().filter(|(e, ..)| matches!(e.rank, Rank::Boss | Rank::Mini)) {
            e.hp = ((e.max_hp as f32 * f).ceil() as u32).max(1);
        }
    }
    if std::env::var_os("BT_BOSS_MID").is_some() {
        let mid = Vec2::new(terrain.width() / 2.0, view.bottom + view.size * 0.6);
        for (_, tank, mut tf) in new_enemies.iter_mut().filter(|(e, ..)| e.rank == Rank::Boss) {
            if let Some(at) = open_spot(mid, |at| !terrain.blocks_tank(crate::geom::rect_at(at, tank.size))) {
                tf.translation = at.extend(tf.translation.z);
            }
        }
    }
    if env_f32("BT_GRENADE").is_some_and(|s| !*grenade && run.phase == Phase::Play && run.clock >= s)
        && let Some((_, _, tf)) = tanks.iter().find(|(t, ..)| t.team == Team::Player(0))
    {
        super::powerup::drop(&mut commands, rules::PowerKind::Grenade, tf.translation.xy());
        *grenade = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_out_of_a_shells_lane_or_shoots_it_down() {
        let pos = Vec2::new(100.0, 100.0);
        let open = |_: Vec2| true;
        let shell = [(Vec2::new(102.0, 180.0), Dir::Down, 140.0)];
        assert_eq!(guard((pos, Dir::Down, 16.0), None, &[], &[], true, open), None, "nothing coming");
        assert_eq!(guard((pos, Dir::Down, 16.0), Some(Dir::Left), &shell, &[], false, open), None, "already leaving its lane");
        let side = guard((pos, Dir::Down, 16.0), None, &shell, &[], false, open);
        assert!(matches!(side, Some((Some(Dir::Left | Dir::Right), false))), "gun busy: sidestep, got {side:?}");
        assert_eq!(guard((pos, Dir::Up, 16.0), Some(Dir::Up), &shell, &[], true, open), Some((Some(Dir::Up), true)), "head-on: fire");
        let boxed = |at: Vec2| at == pos;
        assert_eq!(guard((pos, Dir::Left, 16.0), None, &shell, &[], true, boxed), Some((Some(Dir::Up), true)), "boxed in: shoot it");
    }

    #[test]
    fn gets_out_of_two_lit_bands_crossing_on_it() {
        // Its own marked row and column, the boss's just above and beside: down out of the rows, then sideways.
        let bands = [(true, 4136.0), (false, 168.0), (true, 4112.0), (false, 152.0)];
        let boss = crate::geom::rect_at(Vec2::new(168.0, 4136.0), 32.0);
        let free = |a: Vec2| !crate::geom::overlaps(boss, crate::geom::rect_at(a, 16.0));
        let out = guard((Vec2::new(152.0, 4112.0), Dir::Up, 16.0), Some(Dir::Up), &[], &bands, true, free);
        assert!(matches!(out, Some((Some(Dir::Down | Dir::Left), false))), "got {out:?}");
    }

    #[test]
    fn leaves_a_lit_band_by_the_nearer_side_unless_walled() {
        let pos = Vec2::new(100.0, 100.0);
        assert_eq!(guard((pos, Dir::Down, 16.0), None, &[], &[(true, 104.0)], true, |_| true), Some((Some(Dir::Down), false)));
        assert_eq!(guard((pos, Dir::Down, 16.0), None, &[], &[(true, 104.0)], true, |a: Vec2| a.y >= 100.0), Some((Some(Dir::Up), false)));
        assert_eq!(guard((pos, Dir::Down, 16.0), Some(Dir::Up), &[], &[(false, 140.0)], true, |_| true), None, "a column well clear");
    }

    #[test]
    fn enemies_hold_point_blank_shots_at_a_pilot() {
        let pilots = [(Vec2::new(100.0, 100.0), 16.0)];
        assert!(unfair(Vec2::new(104.0, 160.0), Dir::Down, 8.0, &pilots), "60 above, aiming down at it");
        assert!(!unfair(Vec2::new(104.0, 260.0), Dir::Down, 8.0, &pilots), "far enough to dodge");
        assert!(!unfair(Vec2::new(104.0, 160.0), Dir::Up, 8.0, &pilots), "facing away");
        assert!(!unfair(Vec2::new(130.0, 160.0), Dir::Down, 8.0, &pilots), "a lane beside it");
    }

    #[test]
    fn the_boss_goes_on_open_ground_nearest_the_middle() {
        let mid = Vec2::new(104.0, 120.0);
        assert_eq!(open_spot(mid, |_| true), Some(mid));
        assert_eq!(open_spot(mid, |a| a.y < 115.0), Some(Vec2::new(104.0, 112.0)));
        assert_eq!(open_spot(mid, |_| false), None);
    }

    #[test]
    fn duels_from_the_column_or_the_row_sliding_back_into_line() {
        let boss = (Vec2::new(120.0, 200.0), 32.0);
        let open = |_: Dir| true;
        let mut a = false;
        // Player 1 under it, lined up and facing it: hold and fire.
        assert_eq!(duel((Vec2::new(118.0, 100.0), Dir::Up), 0, boss, &mut a, open), (None, true));
        // Turned away: turn back, no shot yet.
        assert_eq!(duel((Vec2::new(118.0, 100.0), Dir::Left), 0, boss, &mut a, open), (Some(Dir::Up), false));
        // It drove 20 to the right: slide after it until centred again.
        assert_eq!(duel((Vec2::new(100.0, 100.0), Dir::Up), 0, boss, &mut a, open), (Some(Dir::Right), false));
        assert_eq!(duel((Vec2::new(112.0, 100.0), Dir::Right), 0, boss, &mut a, open), (Some(Dir::Right), false), "still sliding");
        assert_eq!(duel((Vec2::new(119.0, 100.0), Dir::Right), 0, boss, &mut a, open), (Some(Dir::Up), false));
        // Player 2 beside it: its row.
        let mut b = false;
        assert_eq!(duel((Vec2::new(30.0, 200.0), Dir::Right), 1, boss, &mut b, open), (None, true));
        // Player 2 right under it: the column, not a drive into the boss to reach its row.
        assert_eq!(duel((Vec2::new(120.0, 100.0), Dir::Up), 1, boss, &mut b, open), (None, true));
    }

    #[test]
    fn the_boss_patrols_the_middle_half() {
        assert_eq!(patrol(100.0, Dir::Right, false, 208.0), Dir::Right);
        assert_eq!(patrol(160.0, Dir::Right, false, 208.0), Dir::Left);
        assert_eq!(patrol(100.0, Dir::Right, true, 208.0), Dir::Left, "blocked");
        assert_eq!(patrol(40.0, Dir::Left, false, 208.0), Dir::Right);
    }

    #[test]
    fn finds_the_boss_it_is_too_close_to() {
        let pos = Vec2::new(100.0, 100.0);
        assert_eq!(big_foe(pos, 16.0, &[Vec2::new(104.0, 130.0)], &[32.0]), Some((6.0, Dir::Down)));
        assert_eq!(big_foe(pos, 16.0, &[Vec2::new(150.0, 104.0), Vec2::new(60.0, 100.0)], &[32.0, 16.0]), Some((26.0, Dir::Left)));
        assert_eq!(big_foe(pos, 16.0, &[Vec2::new(104.0, 130.0)], &[16.0]), None, "tanks don't count");
    }

    #[test]
    fn never_fires_down_a_line_through_something() {
        let pos = Vec2::new(100.0, 100.0);
        assert!(on_line(pos, Dir::Down, Vec2::new(104.0, 8.0), 20.0));
        assert!(!on_line(pos, Dir::Up, Vec2::new(104.0, 8.0), 20.0));
        assert!(!on_line(pos, Dir::Left, Vec2::new(30.0, 130.0), 10.0));
    }

    #[test]
    fn classic_pilot_guards_the_base_until_an_enemy_comes_near_it() {
        let base = Vec2::new(104.0, 8.0);
        let far = [Vec2::new(100.0, 190.0)];
        assert_eq!(pilot_goal(Mode::Classic, 0, Vec2::ZERO, &far, base, 208.0, |_, _| true), base + Vec2::new(-32.0, 24.0));
        let close = [Vec2::new(150.0, 60.0), Vec2::new(100.0, 190.0)];
        let pos = Vec2::new(140.0, 20.0);
        assert_eq!(pilot_goal(Mode::Classic, 0, pos, &close, base, 208.0, |_, _| true), Vec2::new(150.0, -36.0), "under it, kept back");
        assert_eq!(pilot_goal(Mode::Classic, 1, pos, &close, base, 208.0, |_, _| true), Vec2::new(54.0, 60.0), "player 2: beside it");
    }

    #[test]
    fn city_pilot_lines_up_on_an_enemy_it_can_shoot_else_drives_on_up() {
        let pos = Vec2::new(60.0, 300.0);
        assert_eq!(pilot_goal(Mode::City, 0, pos, &[], Vec2::ZERO, 400.0, |_, _| true), Vec2::new(60.0, 424.0));
        let foes = [Vec2::new(140.0, 310.0), Vec2::new(90.0, 380.0)];
        assert_eq!(pilot_goal(Mode::City, 0, pos, &foes, Vec2::ZERO, 400.0, |_, _| true), Vec2::new(44.0, 310.0), "same row");
        // Behind a wall from there: the next one, in its column.
        let walled = |_: Vec2, at: Vec2| at != foes[0];
        assert_eq!(pilot_goal(Mode::City, 0, pos, &foes, Vec2::ZERO, 400.0, walled), Vec2::new(90.0, 284.0));
        // Right under a boss: back off down its column.
        let boss = [Vec2::new(104.0, 330.0)];
        assert_eq!(pilot_goal(Mode::City, 0, Vec2::new(100.0, 300.0), &boss, Vec2::ZERO, 400.0, |_, _| true), Vec2::new(104.0, 234.0));
    }
}
