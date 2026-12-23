//! BOOT CAMP (PLAY -> BOOT CAMP): General Boomsworth drills the recruits up a road of stations (`levels/drill.txt`,
//! one screen each, script in `steps`). The view climbs to a step's station and waits there; the step begins once it
//! arrives. Each step is one line from the general and a goal: press A, drive onto a target (past guns, maybe), or
//! clear what he sends (power-ups to pick up once his enemies are out, the enemies to destroy). Losing a tank or
//! stunning the partner makes him angry; HQ falling (or shot by a recruit) too, and the step starts over; dawdling
//! makes him grumble. Tanks never run out. Offline only, a practice run (`Session::practice`): nothing counts.

pub mod steps;

use super::city::scroll_to;
use super::stage::spawn_enemy;
use super::*;
use crate::geom::{overlaps, rect_at};
use crate::rng::Rng;
use crate::rules::{EnemyKind, Rank};
use crate::terrain::{Terrain, Tile};
pub use steps::{Goal, STATIONS, STEPS, Stars, graduation, medals};
use steps::{HQ_LOST, LOST, NAG, OWN_HQ, PRAISE, STUNNED};

/// Where the view keeps the lead recruit: low, so the next station shows up ahead.
const LEAD_AT: f32 = 40.0;
/// At most this many of his enemies at once.
const MAX_FOES: usize = 4;
/// Seconds between his enemies on a step without power-ups.
const FOE_GAP: f32 = 1.6;
const PRAISE_TIME: f32 = 1.6;
const YELL_TIME: f32 = 3.0;
/// Seconds on one step before he grumbles (once).
const NAG_AFTER: f32 = 40.0;

/// The general's face.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mood {
    Stern,
    Angry,
    Pleased,
}

#[derive(Resource, Default)]
pub struct Drill {
    pub step: usize,
    /// Seconds on this step.
    pub t: f32,
    /// The view is at the step's station and its target / guns / timers are out.
    begun: bool,
    /// Goal met: the general praises this long, then the next step.
    praise: f32,
    /// Enemies of this step sent so far.
    sent: usize,
    spawn_in: f32,
    /// Power-ups of this step put out so far.
    items: usize,
    /// Times he got angry: tanks lost, partners stunned, HQ lost.
    pub anger: u32,
    yell: Option<(&'static str, Mood)>,
    yell_for: f32,
    nagged: bool,
}

impl Drill {
    /// What the general says now, and his face.
    pub fn line(&self) -> (&'static str, Mood) {
        if let Some(y) = self.yell {
            return y;
        }
        if self.praise > 0.0 {
            return (PRAISE[self.step % PRAISE.len()], Mood::Pleased);
        }
        let last = self.step + 1 == STEPS.len();
        if last {
            (graduation(self.anger), if self.anger < 4 { Mood::Pleased } else { Mood::Angry })
        } else {
            (STEPS[self.step].say, Mood::Stern)
        }
    }

    /// The recruits still drive up to the step's station. Read off the view, not `begun`: that drops for a frame
    /// between two steps on one station, which flashed the road arrow and DRIVE ON.
    pub fn on_the_road(&self, view_bottom: f32) -> bool {
        view_bottom < STATIONS[STEPS[self.step].at].bottom
    }

    fn yell(&mut self, line: &'static str, mood: Mood) {
        self.yell = Some((line, mood));
        self.yell_for = YELL_TIME;
    }

    /// The step from the start: a new one, or this one again after HQ fell.
    fn restart(&mut self, step: usize) {
        *self = Drill { step, anger: self.anger, yell: self.yell, yell_for: self.yell_for, ..default() };
    }
}

/// Target on a `Reach` / `Run` step; `ui::drill` draws it.
#[derive(Component)]
pub struct Mark;
/// The general's power-up on a `Clear` step.
#[derive(Component)]
pub struct Item;
/// The general's enemies on a `Clear` step, and the guns on a `Run` step.
#[derive(Component)]
pub struct Foe;

pub fn start(commands: &mut Commands) {
    commands.insert_resource(Drill::default());
}

pub fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        (scroll.in_set(Sim).after(stage::tick_timers).before(tank::player_control), run.in_set(Sim).after(stage::check_end))
            .run_if(resource_exists::<Drill>),
    )
    .add_systems(OnExit(Screen::Stage), |mut commands: Commands| commands.remove_resource::<Drill>());
}

/// A player's tank sits on the target at `at` (centres within a few units: the tank snaps to the 8-unit grid).
pub fn on_target(at: Vec2, tank: Vec2) -> bool {
    at.distance(tank) < 6.0
}

/// The view follows the recruits up the road, never past the current step's station.
fn scroll(mut view: ResMut<View>, time: Res<Time>, drill: Res<Drill>, tanks: Query<(&Tank, &Transform)>) {
    let ys: Vec<f32> = tanks.iter().filter(|(t, _)| matches!(t.team, Team::Player(_))).map(|(_, tf)| tf.translation.y).collect();
    let limit = STATIONS[STEPS[drill.step].at].bottom;
    view.bottom = scroll_to(view.bottom, &ys, limit, false, rules::VIEW_CATCH_UP * time.delta_secs(), LEAD_AT);
}

fn run(
    mut commands: Commands,
    time: Res<Time>,
    mut drill: ResMut<Drill>,
    mut run: ResMut<StageRun>,
    mut session: ResMut<Session>,
    devices: Res<DeviceIntents>,
    view: Res<View>,
    mut terrain: ResMut<Terrain>,
    mut feats: MessageReader<Feat>,
    tanks: Query<(&Tank, &Transform)>,
    mut guns: Query<(&Tank, &mut Gun)>,
    (mut drops, bases): (Query<&mut Transform, (Added<PowerUp>, Without<Item>, Without<Tank>)>, Query<(), With<Base>>),
    (marks, items, foes): (Query<Entity, With<Mark>>, Query<Entity, With<Item>>, Query<Entity, With<Foe>>),
    mut rng: ResMut<Rng>,
    mut sfx: MessageWriter<Sfx>,
    (mut progress, mut pull, mut rec, platform, settings): (
        ResMut<super::progress::Progress>,
        ResMut<super::cloud::Pull>,
        ResMut<crate::achieve::Record>,
        Res<crate::Platform>,
        Res<crate::settings::Settings>,
    ),
) {
    if run.phase != Phase::Play {
        return;
    }
    let dt = time.delta_secs();
    let d = &mut *drill;
    let step = &STEPS[d.step];
    let station = &STATIONS[step.at];
    // Tanks never run out in boot camp.
    for s in session.slots.iter_mut().flatten() {
        s.lives = s.lives.max(2);
    }
    // HQ stands only on its own screen: elsewhere enemies hunt the recruits instead of a far-off base.
    if step.at + 1 == STATIONS.len() && bases.is_empty() {
        commands.spawn((Base(0), Transform::from_translation(terrain.base_pos().extend(0.0)), DespawnOnExit(Screen::Stage)));
    }
    // ponytail: a flashing tank's drop picks a classic-field spot (the road's first screen); it goes to the station's.
    for mut tf in &mut drops {
        tf.translation = station.items.first().map_or(tf.translation, |p| p.extend(0.0));
    }
    d.t += dt;
    d.yell_for -= dt;
    if d.yell_for <= 0.0 {
        d.yell = None;
    }
    let mut own_goal = false;
    for f in feats.read() {
        match *f {
            Feat::Lost { .. } => {
                d.yell(LOST[d.anger as usize % LOST.len()], Mood::Angry);
                d.anger += 1;
            }
            Feat::Stun { .. } => {
                d.yell(STUNNED, Mood::Angry);
                d.anger += 1;
            }
            Feat::OwnBase { .. } => own_goal = true,
            _ => {}
        }
    }
    if !run.base_alive[0] {
        d.yell(if own_goal { OWN_HQ } else { HQ_LOST }, Mood::Angry);
        d.anger += 1;
        run.base_alive[0] = true;
        run.shovel[0] = 0.0;
        terrain.set_ring(0, Tile::Brick);
        marks.iter().chain(&items).chain(&foes).for_each(|e| commands.entity(e).despawn());
        d.restart(d.step);
        return;
    }
    if d.praise > 0.0 {
        d.praise -= dt;
        if d.praise <= 0.0 {
            d.restart(d.step + 1);
        }
        return;
    }
    if !d.begun {
        if d.on_the_road(view.bottom) {
            return; // still driving up to the station
        }
        d.begun = true;
        d.spawn_in = 1.0;
        if step.stars == Stars::Off {
            set_stars(&mut session, &mut guns, |_| 0);
        }
        match step.goal {
            Goal::Reach(at) => mark(&mut commands, at),
            Goal::Run(at, spots) => {
                mark(&mut commands, at);
                for &p in spots {
                    let e = spawn_enemy(&mut commands, EnemyKind::Basic, Rank::Turret, p, false, (1, 1), &mut rng);
                    commands.entity(e).insert(Foe);
                }
            }
            _ => {}
        }
    }
    if let Stars::AtLeast(n) = step.stars {
        set_stars(&mut session, &mut guns, |l| l.max(n));
    }
    if step.goal != Goal::Talk && d.t > NAG_AFTER && !d.nagged {
        d.nagged = true;
        d.yell(NAG[d.step % NAG.len()], Mood::Angry);
    }
    let on = |at: Vec2| tanks.iter().any(|(t, tf)| matches!(t.team, Team::Player(_)) && on_target(at, tf.translation.xy()));
    let done = match step.goal {
        Goal::Talk => d.t > 0.5 && (0..2).any(|i| session.intent(i, &devices).confirm),
        Goal::Reach(at) | Goal::Run(at, _) => on(at),
        Goal::Clear(powers, list) => {
            d.spawn_in -= dt;
            // Stations with power-ups only have no enemy spots: never index those.
            let free = |at: Vec2| !tanks.iter().any(|(t, tf)| overlaps(rect_at(at, 16.0), rect_at(tf.translation.xy(), t.size)));
            let spot = foe_spot(station, d.sent).filter(|&at| free(at));
            if let Some(at) = spot.filter(|_| d.sent < list.len() && d.spawn_in <= 0.0 && foes.iter().count() < MAX_FOES) {
                let bonus = list == &steps::EXAM[..] && d.sent == 2;
                let e = spawn_enemy(&mut commands, list[d.sent], Rank::Normal, at, bonus, (1, 1), &mut rng);
                commands.entity(e).insert(Foe);
                d.sent += 1;
                d.spawn_in = foe_gap(powers.is_empty(), d.sent == list.len());
            }
            if d.sent == list.len() && d.spawn_in <= 0.0 && items.is_empty() && d.items < powers.len() {
                let at = station.items[d.items % station.items.len()];
                commands.spawn((PowerUp(powers[d.items]), Item, Transform::from_translation(at.extend(0.0)), DespawnOnExit(Screen::Stage)));
                sfx.write(Sfx::PowerAppear);
                d.items += 1;
                // A frame for the spawn to land, so the empty query below isn't read as "picked up".
                d.spawn_in = 0.1;
            }
            d.spawn_in <= 0.0 && d.sent == list.len() && d.items == powers.len() && items.is_empty() && foes.is_empty()
        }
    };
    if !done {
        return;
    }
    marks.iter().chain(&foes).for_each(|e| commands.entity(e).despawn());
    if d.step + 1 == STEPS.len() {
        run.phase = Phase::Won;
        run.timer = rules::END_DELAY;
        sfx.write(Sfx::ExtraLife);
        // Graduation moves the course below the cards (`Progress::drilled`), saved here and in the cloud copy.
        if !progress.drill {
            progress.drill = true;
            progress.save_local();
            pull.want = true;
        }
        // Hosts with achievements; EASY MODE earns none, as everywhere. `achieve::mirror` tells the host off the stage.
        if platform.achieve.is_some() && !settings.easy_mode {
            for key in medals(d.anger) {
                rec.unlock(key);
            }
        }
    } else if step.goal == Goal::Talk {
        d.restart(d.step + 1);
        sfx.write(Sfx::MenuMove);
    } else {
        d.praise = PRAISE_TIME;
        sfx.write(Sfx::MenuPick);
    }
}

/// Seconds until the next enemy, or after the last one until the power-up. With a power-up (grenade, clock) they all
/// come at once and it appears as they stop twinkling, so they're still there to use it on (owner: a gap each and
/// the first ones were dead before it showed).
fn foe_gap(no_powers: bool, last: bool) -> f32 {
    match (no_powers, last) {
        (true, _) => FOE_GAP,
        (false, false) => 0.0,
        (false, true) => rules::SPAWN_TIME,
    }
}

/// Where the step's next enemy comes in; `None` on a station without enemy spots.
fn foe_spot(station: &steps::Station, sent: usize) -> Option<Vec2> {
    station.foes.get(sent % station.foes.len().max(1)).copied()
}

fn mark(commands: &mut Commands, at: Vec2) {
    commands.spawn((Mark, Transform::from_translation(at.extend(0.0)), DespawnOnExit(Screen::Stage)));
}

/// Every joined recruit's star level through `f`, their guns to match.
fn set_stars(session: &mut Session, guns: &mut Query<(&Tank, &mut Gun)>, f: impl Fn(u8) -> u8) {
    for (i, slot) in session.slots.iter_mut().enumerate() {
        let Some(s) = slot.as_mut() else { continue };
        let level = f(s.level);
        if level == s.level {
            continue;
        }
        s.level = level;
        for (_, mut gun) in guns.iter_mut().filter(|(t, _)| t.team == Team::Player(i)) {
            gun.stats = rules::player_gun(level);
        }
    }
}

#[cfg(test)]
mod tests;
