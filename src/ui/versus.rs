//! VERSUS screens (ADR 0019) around the duel: VERSUS SETUP (size, map, NPC army points, rounds; either pad) and the
//! results after each round: who took it, round wins per player, tanks destroyed. A plays the next round, or a
//! rematch with the same setup once the match is decided; B goes back to the title.

use super::screens::{ScreenTime, advance_pressed};
use super::*;
use crate::game::versus::Match;
use crate::game::{Screen, Session, Sfx};
use crate::geom::Dir;
use crate::gfx::Gfx;
use crate::input::DeviceIntents;
use crate::rules::{ARMY_BUDGETS, MATCH_ROUNDS};

pub fn plugin(app: &mut App) {
    app.insert_resource(Setup::default())
        .add_systems(OnEnter(Screen::VersusSetup), spawn_setup)
        .add_systems(Update, (setup_input, setup_refresh).chain().run_if(in_state(Screen::VersusSetup)))
        .add_systems(OnEnter(Screen::VersusResults), spawn)
        .add_systems(Update, input.run_if(in_state(Screen::VersusResults)));
}

/// The setup under the cursor, kept between matches: the row (SIZE, MAP, NPC ARMY, ROUNDS) and each row's choice
/// (LARGE or NORMAL; map 0 = RANDOM, else 1-based among that size's maps; indexes into `ARMY_BUDGETS` /
/// `MATCH_ROUNDS`).
#[derive(Resource, Clone, Copy, PartialEq, Debug)]
struct Setup {
    row: usize,
    large: bool,
    map: usize,
    army: usize,
    rounds: usize,
}

impl Default for Setup {
    fn default() -> Self {
        // LARGE first (ADR 0023, owner: on NORMAL the first rush decided the round).
        Setup { row: 0, large: true, map: 0, army: 2, rounds: 1 }
    }
}

/// Rows of the setup, top to bottom.
const ROWS: usize = 4;

pub(super) fn reset(world: &mut World) {
    world.insert_resource(Setup::default());
}

impl Setup {
    /// Up/down picks a row, left/right changes its choice; everything stops at its ends. A new size starts on RANDOM
    /// (map numbers are per size). `maps`: how many maps each size has, NORMAL then LARGE. True if anything moved.
    fn step(&mut self, dir: Dir, maps: [usize; 2]) -> bool {
        let before = *self;
        match dir {
            Dir::Up => self.row = self.row.saturating_sub(1),
            Dir::Down => self.row = (self.row + 1).min(ROWS - 1),
            Dir::Left | Dir::Right if self.row == 0 => {
                self.large = dir == Dir::Right;
                if self.large != before.large {
                    self.map = 0;
                }
            }
            Dir::Left | Dir::Right => {
                let (v, last) = match self.row {
                    1 => (&mut self.map, maps[self.large as usize]),
                    2 => (&mut self.army, ARMY_BUDGETS.len() - 1),
                    _ => (&mut self.rounds, MATCH_ROUNDS.len() - 1),
                };
                *v = if dir == Dir::Left { v.saturating_sub(1) } else { (*v + 1).min(last) };
            }
        }
        *self != before
    }

    fn line(&self, row: usize) -> String {
        let s = match row {
            0 if self.large => t("SIZE   LARGE").into(),
            0 => t("SIZE   NORMAL").into(),
            1 if self.map == 0 => t("MAP   RANDOM").into(),
            1 => tf("MAP   {}", &[&self.map]),
            2 => match ARMY_BUDGETS[self.army] {
                0 => t("NPC ARMY   OFF").into(),
                n => tf("NPC ARMY   {} POINTS", &[&n]),
            },
            _ => match MATCH_ROUNDS[self.rounds] {
                1 => t("ROUNDS   1").into(),
                n => tf("ROUNDS   BEST OF {}", &[&n]),
            },
        };
        menu_label(row == self.row, &s)
    }
}

/// A map tile: its size (LARGE?) and number (0 = RANDOM).
#[derive(Component)]
struct MapTile(bool, usize);

/// The tile grid of one size (LARGE?); only the chosen size's shows.
#[derive(Component)]
struct MapGrid(bool);

fn map_counts() -> [usize; 2] {
    [false, true].map(crate::versus_map::count)
}

fn spawn_setup(mut session: ResMut<Session>, mut commands: Commands, gfx: Res<Gfx>, setup: Res<Setup>, mut heads: Headings) {
    crate::game::bot::release(&mut session);
    commands.spawn((screen_root(), DespawnOnExit(Screen::VersusSetup))).with_children(|root| {
        root.spawn(heads.node(if session.players() == 1 { t("VS CPU") } else { t("VERSUS") }, Block::Steel, 7.0));
        root.spawn(Node { height: vh(1), ..default() });
        for row in 0..2 {
            root.spawn((text(setup.line(row), 3.6, INK), MenuLine(row)));
        }
        for large in [false, true] {
            root.spawn((
                Node {
                    display: if large == setup.large { Display::Grid } else { Display::None },
                    grid_template_columns: RepeatedGridTrack::auto(9),
                    column_gap: vh(1.2),
                    row_gap: vh(1.2),
                    ..default()
                },
                MapGrid(large),
            ))
            .with_children(|row| {
                for i in 0..=crate::versus_map::count(large) {
                    row.spawn((
                        Node {
                            width: vh(10),
                            height: vh(10),
                            border: UiRect::all(vh(0.5)),
                            border_radius: BorderRadius::all(vh(1.2)),
                            align_items: AlignItems::Center,
                            justify_content: JustifyContent::Center,
                            ..default()
                        },
                        BorderColor::all(DIM),
                        BackgroundColor(Color::srgb(0.06, 0.065, 0.08)),
                        Outline::new(vh(0.5), vh(0.5), Color::NONE),
                        MapTile(large, i),
                    ))
                    .with_children(|tile| {
                        if i == 0 {
                            tile.spawn(text("?", 6.0, GOLD));
                        } else {
                            tile.spawn((
                                ImageNode::new(gfx.versus_maps[large as usize][i - 1].clone()),
                                Node { width: percent(100), height: percent(100), border_radius: BorderRadius::all(vh(0.7)), ..default() },
                            ));
                        }
                    });
                }
            });
        }
        root.spawn(Node { height: vh(1), ..default() });
        for row in 2..ROWS {
            root.spawn((text(setup.line(row), 3.6, INK), MenuLine(row)));
        }
        root.spawn(Node { height: vh(2), ..default() });
        root.spawn(text(t("up/down choose   left/right change   A start   B back"), 2.4, DIM));
    });
}

fn setup_input(
    mut session: ResMut<Session>,
    net: Res<crate::net::Net>,
    mut commands: Commands,
    devices: Res<DeviceIntents>,
    mut setup: ResMut<Setup>,
    mut next: ResMut<NextState<Screen>>,
    mut sfx: MessageWriter<Sfx>,
) {
    let nav = devices.menu();
    if nav.nav.is_some_and(|d| setup.step(d, map_counts())) {
        sfx.write(Sfx::MenuMove);
    }
    if nav.back {
        next.set(Screen::Play);
    } else if nav.confirm || nav.start {
        crate::game::bot::seat(&mut session, net.linked());
        if session.players() != 2 {
            return;
        }
        let budget = ARMY_BUDGETS[setup.army];
        commands.insert_resource(Match { large: setup.large, ..Match::new(setup.map, budget, MATCH_ROUNDS[setup.rounds]) });
        sfx.write(Sfx::MenuPick);
        next.set(if budget > 0 { Screen::Draft } else { Screen::Stage });
    }
}

fn setup_refresh(
    time: Res<Time>,
    setup: Res<Setup>,
    mut lines: Query<(&MenuLine, &mut Text, &mut TextColor)>,
    mut tiles: Query<(&MapTile, &mut BorderColor, &mut Outline)>,
    mut grids: Query<(&MapGrid, &mut Node)>,
) {
    for (grid, mut node) in &mut grids {
        let want = if grid.0 == setup.large { Display::Grid } else { Display::None };
        if node.display != want {
            node.display = want;
        }
    }
    let pulse = 0.75 + 0.25 * (time.elapsed_secs() * 5.0).sin();
    for (line, mut txt, mut color) in &mut lines {
        set_text(&mut txt, setup.line(line.0));
        color.0 = if line.0 == setup.row { INK } else { DIM };
    }
    for (tile, mut border, mut outline) in &mut tiles {
        let chosen = tile.1 == setup.map && tile.0 == setup.large;
        *border = BorderColor::all(if chosen { GOLD } else { DIM });
        outline.color = if chosen && setup.row == 1 { Color::WHITE.with_alpha(pulse) } else { Color::NONE };
    }
}

pub(super) fn player_label(session: &Session, p: usize) -> String {
    if session.is_cpu(p) { t("CPU").to_owned() } else { tf("PLAYER {}", &[&(p + 1)]) }
}

/// The round's end banner and the results heading.
pub fn head(session: &Session, last: Option<usize>) -> String {
    match last {
        Some(p) if session.is_cpu(p) => t("CPU WINS").into(),
        Some(p) => tf("PLAYER {} WINS", &[&(p + 1)]),
        None => t("DRAW").into(),
    }
}

/// The results' line under the heading: the round, or the match once it is decided.
fn subhead(duel: &Match) -> String {
    match duel.result() {
        Some(Some(_)) => tf("takes the match {} - {}", &[&duel.wins[0], &duel.wins[1]]),
        Some(None) => tf("match drawn {} - {}", &[&duel.wins[0], &duel.wins[1]]),
        None if duel.last.is_some() => tf("takes round {} (best of {})", &[&duel.round, &duel.rounds]),
        None => tf("round {} drawn (best of {})", &[&duel.round, &duel.rounds]),
    }
}

fn spawn(mut commands: Commands, session: Res<Session>, duel: Res<Match>, mut time: ResMut<ScreenTime>, mut heads: Headings) {
    time.0 = 0.0;
    let over = duel.result();
    commands.spawn((screen_root(), DespawnOnExit(Screen::VersusResults))).with_children(|r| {
        r.spawn(heads.node(&head(&session, over.unwrap_or(duel.last)), Block::Gold, 8.0));
        r.spawn(text(subhead(&duel), 3.4, DIM));
        r.spawn(Node { height: vh(3), ..default() });
        r.spawn(Node { column_gap: vh(8), align_items: AlignItems::Center, ..default() }).with_children(|row| {
            for p in 0..2 {
                if p == 1 {
                    row.spawn(text("-", 9.0, DIM));
                }
                row.spawn(Node { flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: vh(1), ..default() })
                    .with_children(|c| {
                        c.spawn(text(player_label(&session, p), 4.0, [GOLD, GREEN][p]));
                        c.spawn(text(duel.wins[p].to_string(), 9.0, INK));
                        let (frags, npcs) = session.slots[p].as_ref().map_or((0, 0), |s| (s.frags, s.kills.iter().sum::<u32>()));
                        c.spawn(text(tf("{} tanks destroyed", &[&frags]), 2.8, DIM));
                        if duel.budget > 0 {
                            c.spawn(text(tf("{} NPCs destroyed", &[&npcs]), 2.8, DIM));
                        }
                    });
            }
        });
        r.spawn(Node { height: vh(3), ..default() });
        r.spawn(text(if over.is_some() { t("A rematch   B title") } else { t("A next round   B title") }, 3.0, DIM));
    });
}

fn input(
    t: Res<Time>,
    mut time: ResMut<ScreenTime>,
    session: Res<Session>,
    mut duel: ResMut<Match>,
    devices: Res<DeviceIntents>,
    mut next: ResMut<NextState<Screen>>,
    mut sfx: MessageWriter<Sfx>,
) {
    if (0..2).any(|i| session.intent(i, &devices).back) {
        next.set(Screen::Title);
    } else if advance_pressed(&mut time, t.delta_secs(), &session, &devices) {
        sfx.write(Sfx::MenuPick);
        if duel.result().is_some() {
            duel.rematch();
            // Same setup; the armies go back to the draft so each player may change theirs.
            next.set(if duel.budget > 0 { Screen::Draft } else { Screen::Stage });
        } else {
            duel.round += 1;
            next.set(Screen::Stage);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_controller_can_skip_training_draft_rematch_and_leave() {
        use crate::game::{Mode, Paused, Slot, progress::Progress};
        use crate::input::{Device, Intent};
        use bevy::state::app::StatesPlugin;
        let mut app = App::new();
        let gfx = Gfx {
            players: vec![default(); 3],
            enemies: vec![default(); 4],
            stage_maps: vec![default()],
            versus_maps: [false, true].map(|large| vec![default(); crate::versus_map::count(large)]),
            ..default()
        };
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .add_message::<bevy::window::AppLifecycle>()
            .insert_resource(gfx)
            .init_resource::<Assets<Image>>()
            .init_resource::<HeadingCache>()
            .init_resource::<crate::settings::Settings>()
            .init_resource::<crate::Platform>()
            .init_resource::<crate::net::Net>()
            .init_resource::<DeviceIntents>()
            .init_resource::<ScreenTime>()
            .add_plugins((crate::game::plugin, super::super::play::plugin, plugin, super::super::draft::plugin))
            .insert_resource(Progress::default())
            .add_systems(OnEnter(Screen::Title), super::super::title::reset_session);
        let frame = |app: &mut App, it| {
            app.world_mut().resource_mut::<DeviceIntents>().0 = vec![(Device::KeysLeft, it)];
            app.update();
            *app.world().resource::<State<Screen>>().get()
        };
        let pick = Intent { confirm: true, ..default() };
        let back = Intent { back: true, ..default() };
        let right = Intent { nav: Some(Dir::Right), ..default() };
        frame(&mut app, default());
        app.world_mut().resource_mut::<Session>().slots[0] = Some(Slot::new(Device::KeysLeft));
        app.world_mut().resource_mut::<NextState<Screen>>().set(Screen::Play);
        for _ in 0..3 {
            frame(&mut app, right);
        }
        frame(&mut app, pick);
        assert_eq!(frame(&mut app, pick), Screen::VersusSetup);
        assert_eq!(frame(&mut app, back), Screen::Draft);
        assert_eq!(frame(&mut app, default()), Screen::VersusSetup);
        assert_eq!(app.world().resource::<Session>().players(), 1);
        frame(&mut app, pick);
        assert_eq!(frame(&mut app, pick), Screen::Draft);
        assert_eq!(frame(&mut app, default()), Screen::Stage);
        assert!(!app.world().resource::<Paused>().0);
        let session = app.world().resource::<Session>();
        assert_eq!(session.mode, Mode::Versus);
        assert_eq!(head(session, Some(1)), "CPU WINS");
        assert_eq!(session.slots[1].as_ref().unwrap().device, Device::Bot);
        assert!(!session.practice && !app.world().resource::<Progress>().drill);
        assert!(app.world().resource::<crate::achieve::Record>().done.is_empty());
        for intent in [pick, back] {
            app.world_mut().resource_mut::<Match>().wins = [2, 0];
            app.world_mut().resource_mut::<NextState<Screen>>().set(Screen::VersusResults);
            frame(&mut app, default());
            app.world_mut().resource_mut::<ScreenTime>().0 = 2.;
            frame(&mut app, intent);
            if intent.confirm {
                assert_eq!(frame(&mut app, pick), Screen::Draft);
                assert_eq!(frame(&mut app, default()), Screen::Stage);
                assert_eq!(app.world().resource::<Match>().wins, [0, 0]);
            }
        }
        assert_eq!(frame(&mut app, default()), Screen::Title);
        assert!(app.world().resource::<Session>().slots[1].is_none());
        assert_eq!(app.world().resource::<Session>().players(), 1);
    }

    #[test]
    fn heading_names_the_winner() {
        assert_eq!(head(&Session::default(), Some(1)), "PLAYER 2 WINS");
        assert_eq!(head(&Session::default(), None), "DRAW");
        let mut m = Match { last: Some(0), wins: [1, 0], ..Match::new(0, 0, 3) };
        assert_eq!(subhead(&m), "takes round 1 (best of 3)");
        m.round = 2;
        m.wins = [2, 0];
        assert_eq!(subhead(&m), "takes the match 2 - 0");
    }

    #[test]
    fn setup_rows_stop_at_their_ends() {
        let maps = [3, 5];
        let mut s = Setup::default();
        assert_eq!(s.line(0), "> SIZE   LARGE <", "LARGE first");
        assert!(!s.step(Dir::Up, maps));
        assert!(!s.step(Dir::Right, maps));
        s.step(Dir::Down, maps);
        assert!(!s.step(Dir::Left, maps), "RANDOM is the first map");
        for _ in 0..7 {
            s.step(Dir::Right, maps);
        }
        assert_eq!(s.map, 5, "LARGE has its own maps");
        assert_eq!(s.line(1), "> MAP   5 <");
        s.step(Dir::Up, maps);
        assert!(s.step(Dir::Left, maps));
        assert_eq!((s.large, s.map), (false, 0), "a new size starts on RANDOM");
        s.step(Dir::Down, maps);
        for _ in 0..7 {
            s.step(Dir::Right, maps);
        }
        assert_eq!(s.map, 3);
        s.step(Dir::Down, maps);
        for _ in 0..3 {
            s.step(Dir::Left, maps);
        }
        assert_eq!((s.army, s.line(2).as_str()), (0, "> NPC ARMY   OFF <"));
        s.step(Dir::Down, maps);
        assert!(!s.step(Dir::Down, maps));
        s.step(Dir::Right, maps);
        assert!(!s.step(Dir::Right, maps));
        assert_eq!(s.line(3), "> ROUNDS   BEST OF 5 <");
    }
}
