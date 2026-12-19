//! CONTROLS (SETTINGS -> CONTROLS): a tab per device (CONTROLLER, and on hosts with a keyboard KEYS 1 / KEYS 2), a
//! card with a row per action and its bindings as key caps, then a "+" cap while there is room. A on a cap waits for
//! the new button or key (5 s; Backspace or a pad's B cancels), A on "+" adds one, X / Delete removes one; RESET puts
//! the tab back to defaults. The CONTROLLER tab also has STICK DEAD ZONE (left / right or A steps it). Every change
//! saves at once (`controls.txt`).

use super::*;
use crate::Platform;
use crate::controls::{self, Bind, Controls, GROUPS, MAX_BINDS, ROWS, Refused};
use crate::game::{Screen, Sfx};
use crate::geom::Dir;
use crate::input::{DeviceIntents, Intent, TouchControls, TvRemote};
use bevy::input::gamepad::GamepadButton;

const WAIT: f32 = 5.0;
const NOTE_SECS: f32 = 3.0;
const CAP: Color = Color::srgb(0.17, 0.18, 0.22);
const CAP_EDGE: Color = Color::srgb(0.09, 0.09, 0.11);
const CAP_LIT: Color = Color::srgb(0.27, 0.23, 0.12);
const CARD: Color = Color::srgb(0.06, 0.065, 0.08);
const STEEL: Color = Color::srgb(0.34, 0.37, 0.44);

/// Cursor: `row` 0 = the tabs, 1..=n the tab's actions, then the dead zone row (CONTROLLER only), then RESET / BACK;
/// `col` across that row.
#[derive(Resource, Default, Clone, Copy, PartialEq, Hash)]
struct Cursor {
    tab: usize,
    row: usize,
    col: usize,
}

/// Seconds left to press the new binding for the cap under the cursor.
#[derive(Resource, Default)]
struct Capture(Option<f32>);

/// A refusal shown in red for a few seconds.
#[derive(Resource, Default)]
struct Note(Option<(String, f32)>);

#[derive(Component)]
struct Panel;

pub fn plugin(app: &mut App) {
    app.init_resource::<Cursor>()
        .init_resource::<Capture>()
        .init_resource::<Note>()
        .add_systems(OnEnter(Screen::Controls), spawn)
        .add_systems(Update, (input, draw).chain().run_if(in_state(Screen::Controls)));
}

fn tabs(platform: &Platform) -> usize {
    if platform.keyboard { GROUPS.len() } else { 1 }
}

/// `controls::ROWS` indices of a tab's actions.
fn actions(tab: usize) -> Vec<usize> {
    (0..ROWS.len()).filter(|&r| ROWS[r].0 == tab).collect()
}

/// Rows between the tabs and RESET / BACK: the actions, plus the dead zone on the CONTROLLER tab.
fn body(tab: usize) -> usize {
    actions(tab).len() + usize::from(tab == 0)
}

/// The cursor is on the dead zone row.
fn on_dead_zone(cur: Cursor) -> bool {
    cur.tab == 0 && cur.row == body(0)
}

/// Caps in a row: its bindings, plus "+" while there is room.
fn caps(controls: &Controls, r: usize) -> usize {
    let n = controls.0[r].len();
    n + usize::from(n < MAX_BINDS)
}

/// How many places the cursor has across `row`.
fn width(controls: &Controls, cur: Cursor, tabs: usize) -> usize {
    let acts = actions(cur.tab);
    match cur.row {
        0 => tabs,
        r if r <= acts.len() => caps(controls, acts[r - 1]),
        r if r <= body(cur.tab) => 1,
        _ => 2,
    }
}

fn spawn(mut commands: Commands, mut cur: ResMut<Cursor>, mut capture: ResMut<Capture>, mut note: ResMut<Note>, mut heads: Headings) {
    // `BT_TAB`: the smoke hook's tab.
    let tab = std::env::var("BT_TAB").ok().and_then(|t| t.parse().ok()).filter(|&t| t < GROUPS.len()).unwrap_or(0);
    *cur = Cursor { tab, row: 1, col: 0 };
    capture.0 = None;
    note.0 = None;
    commands.spawn((screen_root(), DespawnOnExit(Screen::Controls))).with_children(|root| {
        root.spawn(heads.node(t("CONTROLS"), Block::Trees, 7.0));
        root.spawn((Node { flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: vh(1.6), ..default() }, Panel));
    });
}

fn refusal(r: usize, b: Bind, why: Refused) -> String {
    let pad = ROWS[r].0 == 0;
    let ga = |o: usize| (t(GROUPS[ROWS[o].0]), t(ROWS[o].1));
    match why {
        Refused::OnlyBindingOf(o) if pad => tf("{} is {} {}'s only button", &[&b.name(), &ga(o).0, &ga(o).1]),
        Refused::OnlyBindingOf(o) => tf("{} is {} {}'s only key", &[&b.name(), &ga(o).0, &ga(o).1]),
        Refused::Full => tf("{} is the most - change or remove one", &[&MAX_BINDS]),
        Refused::Last if pad => tf("{} needs at least one button", &[&ga(r).1]),
        Refused::Last => tf("{} needs at least one key", &[&ga(r).1]),
    }
}

fn input(
    devices: Res<DeviceIntents>,
    keys: Res<ButtonInput<KeyCode>>,
    pads: Query<&Gamepad, (Without<TvRemote>, Without<TouchControls>)>,
    time: Res<Time<Real>>,
    platform: Res<Platform>,
    mut controls: ResMut<Controls>,
    mut cur: ResMut<Cursor>,
    mut capture: ResMut<Capture>,
    mut note: ResMut<Note>,
    mut next: ResMut<NextState<Screen>>,
    mut sfx: MessageWriter<Sfx>,
) {
    let dt = time.delta_secs();
    note.0 = note.0.take().map(|(s, t)| (s, t - dt)).filter(|n| n.1 > 0.0);
    let acts = actions(cur.tab);
    let pad_pressed = |b: GamepadButton| pads.iter().any(|p| p.just_pressed(b));
    if let Some(left) = capture.0 {
        let r = acts[cur.row - 1];
        let got = if ROWS[r].0 == 0 {
            pads.iter().flat_map(|p| p.get_just_pressed().copied().collect::<Vec<_>>()).map(Bind::Pad).find(|b| b.known())
        } else {
            keys.get_just_pressed().copied().map(Bind::Key).find(|b| b.known())
        };
        let cancel = keys.just_pressed(KeyCode::Backspace) || (ROWS[r].0 != 0 && pad_pressed(GamepadButton::East));
        capture.0 = match got {
            Some(b) => {
                let slot = (cur.col < controls.0[r].len()).then_some(cur.col);
                match controls.set(r, slot, b) {
                    Ok(()) => {
                        controls::save(&controls);
                        sfx.write(Sfx::MenuPick);
                    }
                    Err(why) => note.0 = Some((refusal(r, b, why), NOTE_SECS)),
                }
                None
            }
            None if cancel => None,
            None => Some(left - dt).filter(|l| *l > 0.0),
        };
        return;
    }

    let i: Intent = devices.menu();
    let tabs = tabs(&platform);
    let top = if tabs > 1 { 0 } else { 1 };
    let rows = body(cur.tab);
    match i.nav {
        Some(Dir::Up) if cur.row > top => cur.row -= 1,
        Some(Dir::Down) if cur.row <= rows => cur.row += 1,
        Some(d @ (Dir::Left | Dir::Right)) if on_dead_zone(*cur) => {
            controls.step_dead_zone(d == Dir::Right);
            controls::save(&controls);
        }
        Some(Dir::Left) if cur.col > 0 => cur.col -= 1,
        Some(Dir::Right) => cur.col += 1,
        _ => {}
    }
    if cur.row == 0 {
        if matches!(i.nav, Some(Dir::Up)) {
            cur.col = cur.tab; // stepping onto the tabs starts at the open one
        }
        cur.col = cur.col.min(tabs - 1);
        cur.tab = cur.col;
    }
    cur.col = cur.col.min(width(&controls, *cur, tabs) - 1);

    let on_cap = (1..=acts.len()).contains(&cur.row);
    if i.confirm {
        if on_cap {
            capture.0 = Some(WAIT);
        } else if on_dead_zone(*cur) {
            // A steps up and wraps round, like a settings row.
            if controls.1 >= controls::DEAD_ZONE_MAX {
                controls.1 = controls::DEAD_ZONE_MIN;
            } else {
                controls.step_dead_zone(true);
            }
            controls::save(&controls);
        } else if cur.row > rows && cur.col == 0 {
            controls.reset_group(cur.tab);
            controls::save(&controls);
            sfx.write(Sfx::MenuPick);
        } else if cur.row > rows {
            next.set(Screen::Settings);
        }
    }
    if on_cap && (keys.just_pressed(KeyCode::Delete) || pad_pressed(GamepadButton::West)) {
        let r = acts[cur.row - 1];
        if let Some(&b) = controls.0[r].get(cur.col) {
            match controls.remove(r, cur.col) {
                Ok(()) => {
                    controls::save(&controls);
                    sfx.write(Sfx::MenuMove);
                }
                Err(why) => note.0 = Some((refusal(r, b, why), NOTE_SECS)),
            }
            cur.col = cur.col.min(caps(&controls, r) - 1);
        }
    }
    if i.back {
        next.set(Screen::Settings);
    }
    if i.nav.is_some() || i.confirm || i.back {
        sfx.write(Sfx::MenuMove);
    }
}

/// Face buttons in their usual colours, so the caps read like the pad.
fn ink(b: Bind) -> Color {
    match b {
        Bind::Pad(GamepadButton::South) => Color::srgb(0.45, 0.88, 0.42),
        Bind::Pad(GamepadButton::East) => Color::srgb(1.0, 0.42, 0.36),
        Bind::Pad(GamepadButton::West) => Color::srgb(0.42, 0.64, 1.0),
        Bind::Pad(GamepadButton::North) => Color::srgb(1.0, 0.84, 0.30),
        _ => INK,
    }
}

/// A key cap: raised (thicker bottom edge), gold-rimmed under the cursor.
fn cap(p: &mut ChildSpawnerCommands, label: &str, color: Color, lit: bool, ghost: bool) {
    let edge = UiRect { left: vh(0.3), right: vh(0.3), top: vh(0.3), bottom: vh(0.9) };
    let bg = if lit {
        CAP_LIT
    } else if ghost {
        Color::NONE
    } else {
        CAP
    };
    p.spawn((
        Node {
            min_width: vh(7.5),
            height: vh(5.4),
            padding: UiRect::horizontal(vh(1.4)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            border: edge,
            border_radius: BorderRadius::all(vh(0.9)),
            ..default()
        },
        BackgroundColor(bg),
        BorderColor::all(if lit {
            GOLD
        } else if ghost {
            STEEL
        } else {
            CAP_EDGE
        }),
    ))
    .with_child(text(label, 2.8, color));
}

/// Rebuilds the panel when anything on it changed.
fn draw(
    mut commands: Commands,
    controls: Res<Controls>,
    cur: Res<Cursor>,
    capture: Res<Capture>,
    note: Res<Note>,
    platform: Res<Platform>,
    panel: Query<Entity, With<Panel>>,
    mut last: Local<Option<(Controls, Cursor, Option<u32>, Option<String>)>>,
) {
    let Ok(panel) = panel.single() else { return };
    let now = (controls.clone(), *cur, capture.0.map(|l| l.ceil() as u32), note.0.as_ref().map(|n| n.0.clone()));
    if last.as_ref() == Some(&now) {
        return;
    }
    *last = Some(now);
    let tabs = tabs(&platform);
    let acts = actions(cur.tab);
    let waiting = capture.0.map(|l| l.ceil() as u32);
    commands.entity(panel).despawn_children().with_children(|p| {
        if tabs > 1 {
            p.spawn(Node { column_gap: vh(1.2), ..default() }).with_children(|row| {
                for (i, name) in GROUPS.iter().enumerate().take(tabs) {
                    let open = i == cur.tab;
                    row.spawn((
                        Node {
                            padding: UiRect::axes(vh(2.4), vh(0.8)),
                            border: UiRect::all(vh(0.4)),
                            border_radius: BorderRadius::all(vh(1.0)),
                            ..default()
                        },
                        BackgroundColor(if open { CAP_LIT } else { CARD }),
                        BorderColor::all(if cur.row == 0 && open { GOLD } else { STEEL }),
                    ))
                    .with_child(text(t(name), 3.0, if open { GOLD } else { DIM }));
                }
            });
        }
        p.spawn((
            Node {
                width: vh(96),
                flex_direction: FlexDirection::Column,
                row_gap: vh(1.0),
                padding: UiRect::all(vh(2.4)),
                border: UiRect::all(vh(0.5)),
                border_radius: BorderRadius::all(vh(1.6)),
                ..default()
            },
            BorderColor::all(STEEL),
            BackgroundColor(CARD),
        ))
        .with_children(|card| {
            for (k, &r) in acts.iter().enumerate() {
                let here = cur.row == k + 1;
                card.spawn(Node { column_gap: vh(1.2), align_items: AlignItems::Center, ..default() }).with_children(|line| {
                    line.spawn((text(t(ROWS[r].1), 3.4, if here { GOLD } else { INK }), Node { width: vh(18), ..default() }));
                    let binds = &controls.0[r];
                    for col in 0..caps(&controls, r) {
                        let lit = here && cur.col == col;
                        match (binds.get(col), waiting.filter(|_| lit)) {
                            (_, Some(_)) => cap(line, "?", GOLD, true, false),
                            (Some(&b), None) => cap(line, &b.name(), ink(b), lit, false),
                            (None, None) => cap(line, "+", DIM, lit, true),
                        }
                    }
                });
            }
            if cur.tab == 0 {
                let here = on_dead_zone(*cur);
                card.spawn(Node { column_gap: vh(1.2), align_items: AlignItems::Center, ..default() }).with_children(|line| {
                    line.spawn((text(t("STICK DEAD ZONE"), 3.4, if here { GOLD } else { INK }), Node { width: vh(36), ..default() }));
                    cap(line, &format!("< {}% >", controls.1), INK, here, false);
                });
            }
            card.spawn(Node { height: vh(0.8), ..default() });
            card.spawn(Node { column_gap: vh(1.2), justify_content: JustifyContent::Center, ..default() }).with_children(|line| {
                let bottom = cur.row > body(cur.tab);
                cap(line, &tf("RESET {}", &[&t(GROUPS[cur.tab])]), INK, bottom && cur.col == 0, false);
                cap(line, t("BACK"), INK, bottom && cur.col == 1, false);
            });
        });
        let fixed = if cur.tab == 0 {
            t("move: D-pad / left stick      menus: A confirm, B back")
        } else {
            t("menus: FIRE confirms, Backspace goes back")
        };
        p.spawn(text(fixed, 2.3, DIM));
        let pad = cur.tab == 0;
        let (help, color) = if let Some(left) = waiting {
            let action = acts.get(cur.row.wrapping_sub(1)).map_or("", |&r| t(ROWS[r].1));
            let group = t(GROUPS[cur.tab]);
            let s = if pad {
                tf("press a button for {} {} ... {}      Backspace cancels", &[&group, &action, &left])
            } else {
                tf("press a key for {} {} ... {}      Backspace or B cancels", &[&group, &action, &left])
            };
            (s, GOLD)
        } else if let Some((s, _)) = &note.0 {
            (s.clone(), RED)
        } else {
            let here = (1..=acts.len()).contains(&cur.row).then(|| acts[cur.row - 1]);
            let (a, x, b) = if platform.keyboard { ("A / Space", "X / Delete", "B / Backspace") } else { ("A", "X", "B") };
            let s = match here {
                _ if cur.row == 0 => tf("left / right  pick a tab      {} back", &[&b]),
                _ if on_dead_zone(*cur) => tf("left / right  change - raise it if the tank turns by itself      {} back", &[&b]),
                Some(r) if cur.col < controls.0[r].len() => tf("{} change      {} remove      {} back", &[&a, &x, &b]),
                Some(_) if pad => tf("{} add a button      {} back", &[&a, &b]),
                Some(_) => tf("{} add a key      {} back", &[&a, &b]),
                None => tf("{} pick      {} back", &[&a, &b]),
            };
            (s, DIM)
        };
        p.spawn(text(help, 2.6, color));
    });
}
