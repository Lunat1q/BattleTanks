//! CONTROLS (SETTINGS -> CONTROLS): rebind the pads' FIRE / PAUSE and, on hosts with a keyboard, each keyboard
//! layout's moves, FIRE and PAUSE. A on a row waits for the new button or key (5 s without one cancels); RESET
//! DEFAULTS; B back. Saved on every change (`controls.txt`).

use super::*;
use crate::Platform;
use crate::controls::{self, Bind, Controls, GROUPS, ROWS};
use crate::game::{Screen, Sfx};
use crate::geom::Dir;
use crate::input::{DeviceIntents, Intent, TouchControls, TvRemote, merge};

const WAIT: f32 = 5.0;

#[derive(Resource, Default)]
struct Sel(usize);

/// Seconds left to press the new binding for the selected row.
#[derive(Resource, Default)]
struct Waiting(Option<f32>);

/// `controls::ROWS` indices on screen; RESET DEFAULTS and BACK come after them.
fn rows(platform: &Platform) -> Vec<usize> {
    (0..ROWS.len()).filter(|&r| platform.keyboard || ROWS[r].0 == 0).collect()
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Sel>()
        .init_resource::<Waiting>()
        .add_systems(OnEnter(Screen::Controls), spawn)
        .add_systems(Update, (input, refresh).chain().run_if(in_state(Screen::Controls)));
}

fn spawn(mut commands: Commands, mut sel: ResMut<Sel>, mut waiting: ResMut<Waiting>, platform: Res<Platform>, mut heads: Headings) {
    let n = rows(&platform).len();
    sel.0 = 0;
    waiting.0 = None;
    commands.spawn((screen_root(), DespawnOnExit(Screen::Controls))).with_children(|root| {
        root.spawn(heads.node("CONTROLS", Block::Trees, 7.0));
        root.spawn(Node { flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: vh(0.5), ..default() })
            .with_children(|list| {
                for i in 0..n + 2 {
                    list.spawn((text("", 2.8, INK), MenuLine(i)));
                }
            });
        root.spawn(text("A to change   B to go back\nmenus always take A / B; TV remotes and touch keep their buttons", 2.2, DIM))
            .insert(TextLayout::justify(Justify::Center));
    });
}

fn input(
    devices: Res<DeviceIntents>,
    keys: Res<ButtonInput<KeyCode>>,
    pads: Query<&Gamepad, (Without<TvRemote>, Without<TouchControls>)>,
    time: Res<Time<Real>>,
    mut controls: ResMut<Controls>,
    mut sel: ResMut<Sel>,
    mut waiting: ResMut<Waiting>,
    platform: Res<Platform>,
    mut next: ResMut<NextState<Screen>>,
    mut sfx: MessageWriter<Sfx>,
) {
    let rows = rows(&platform);
    if let Some(left) = waiting.0 {
        let r = rows[sel.0];
        let got = if ROWS[r].0 == 0 {
            pads.iter().flat_map(|p| p.get_just_pressed().copied().collect::<Vec<_>>()).map(Bind::Pad).find(|b| b.known())
        } else {
            keys.get_just_pressed().copied().map(Bind::Key).find(|b| b.known())
        };
        waiting.0 = match got {
            Some(b) => {
                controls.bind(r, b);
                controls::save(&controls);
                sfx.write(Sfx::MenuPick);
                None
            }
            None => Some(left - time.delta_secs()).filter(|l| *l > 0.0),
        };
        return;
    }
    let i: Intent = devices.0.iter().map(|(_, i)| *i).fold(Intent::default(), merge);
    let n = rows.len() + 2;
    match i.nav {
        Some(Dir::Up) => sel.0 = (sel.0 + n - 1) % n,
        Some(Dir::Down) => sel.0 = (sel.0 + 1) % n,
        _ => {}
    }
    if i.confirm {
        if sel.0 < rows.len() {
            waiting.0 = Some(WAIT);
        } else if sel.0 == rows.len() {
            *controls = Controls::default();
            controls::save(&controls);
        } else {
            next.set(Screen::Settings);
        }
    }
    if i.back {
        next.set(Screen::Settings);
    }
    if i.nav.is_some() || i.confirm || i.back {
        sfx.write(Sfx::MenuMove);
    }
}

fn refresh(
    controls: Res<Controls>,
    sel: Res<Sel>,
    waiting: Res<Waiting>,
    platform: Res<Platform>,
    mut lines: Query<(&mut Text, &mut TextColor, &MenuLine)>,
) {
    let rows = rows(&platform);
    for (mut t, mut color, MenuLine(i)) in &mut lines {
        let selected = sel.0 == *i;
        let label = match rows.get(*i) {
            Some(&r) => {
                let (group, action) = ROWS[r];
                let value = match waiting.0 {
                    Some(left) if selected => {
                        format!("press a {}... {}", if group == 0 { "button" } else { "key" }, left.ceil() as u32)
                    }
                    _ => format!("< {} >", controls.names(r)),
                };
                format!("{} {action}  {value}", GROUPS[group])
            }
            None if *i == rows.len() => "RESET DEFAULTS".to_string(),
            None => "BACK".to_string(),
        };
        set_text(&mut t, if selected { format!("> {label}") } else { label });
        color.0 = if selected { GOLD } else { INK };
    }
}
