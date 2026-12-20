//! Devices -> per-frame `Intent`. Controllers first; two keyboard layouts so two people can share
//! one keyboard. Everything downstream reads `DeviceIntents` / `Intents`, never raw input.

use crate::controls::Controls;
use crate::game::{Rumble, Session};
use crate::geom::Dir;
use crate::settings::Settings;
use bevy::input::gamepad::{Gamepad, GamepadButton, GamepadRumbleIntensity, GamepadRumbleRequest};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Device {
    /// WASD + Space/F, Esc pauses.
    KeysLeft,
    /// Arrows + Enter/Right Ctrl/Numpad 0, Esc pauses.
    KeysRight,
    Pad(Entity),
    /// Player slot 0/1 of a LAN session (`net`): the same on both machines, fed from the lockstep.
    Net(u8),
    /// The CPU opponent (`game::bot`): its input is made from the field each frame.
    Bot,
}

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Intent {
    /// Held movement direction.
    pub dir: Option<Dir>,
    pub fire: bool,
    pub fire_pressed: bool,
    /// A / Space / Enter just pressed (menus, join).
    pub confirm: bool,
    /// B / Backspace just pressed.
    pub back: bool,
    /// Start / Esc just pressed.
    pub start: bool,
    /// Toggles pause like Start: Back on a TV remote, which has no Start. Only the stage reads it, so Back keeps
    /// meaning "back" in other menus; the pause menu ignores a Back that set this, so it isn't handled twice.
    pub pause: bool,
    /// Direction just pressed (menu navigation).
    pub nav: Option<Dir>,
    /// This player's app went to the background (LAN sessions, where it must reach both machines): pauses a stage.
    pub away: bool,
    /// Touch controls: the stage helps the tank round corners and turns it to meet an incoming shell (`tank.rs`).
    pub assist: bool,
}

/// Intent of every connected device this frame (title screen joins from these), and the device kept off the menus
/// (`menu_muted`).
#[derive(Resource, Default)]
pub struct DeviceIntents(pub Vec<(Device, Intent)>, pub Option<Device>);

/// Player 2's own device, unless P2 MENUS is on: menus answer to player 1 (owner: player 2 kept changing them). Only
/// when player 1 is joined on another device, so a lone player 2 still drives the menus; never over LAN, where each
/// side's menus are the lockstep's.
pub fn menu_muted(slots: [Option<Device>; 2], p2_menus: bool) -> Option<Device> {
    match slots {
        [Some(one), Some(two)] if !p2_menus && one != Device::Bot && one != two && !matches!(two, Device::Net(_)) => Some(two),
        _ => None,
    }
}

impl DeviceIntents {
    /// Devices that may drive menus.
    pub fn menu_devices(&self) -> impl Iterator<Item = &(Device, Intent)> {
        self.0.iter().filter(|(d, _)| *d != Device::Bot && Some(*d) != self.1)
    }
    /// Every menu device's intent, merged.
    pub fn menu(&self) -> Intent {
        self.menu_devices().map(|(_, i)| *i).fold(Intent::default(), merge)
    }
    /// Device `d`'s intent for a menu: nothing from a muted device.
    pub fn menu_get(&self, d: Device) -> Intent {
        if d == Device::Bot || Some(d) == self.1 { Intent::default() } else { self.get(d) }
    }
    pub fn get(&self, d: Device) -> Intent {
        self.0.iter().find(|(dev, _)| *dev == d).map(|(_, i)| *i).unwrap_or_default()
    }
    pub fn connected(&self, d: Device) -> bool {
        self.0.iter().any(|(dev, _)| *dev == d)
    }
}

pub fn merge(a: Intent, b: Intent) -> Intent {
    Intent {
        dir: a.dir.or(b.dir),
        fire: a.fire || b.fire,
        fire_pressed: a.fire_pressed || b.fire_pressed,
        confirm: a.confirm || b.confirm,
        back: a.back || b.back,
        start: a.start || b.start,
        pause: a.pause || b.pause,
        nav: a.nav.or(b.nav),
        away: a.away || b.away,
        assist: a.assist || b.assist,
    }
}

/// A gamepad that is really a TV remote (tagged by a host that feeds its own gamepads): it has no Start, so Back
/// doubles as pause.
#[derive(Component)]
pub struct TvRemote;

/// A gamepad that is really on-screen touch controls (tagged by the host): it keeps its fixed layout (A fires) and
/// gets the driving help (`Intent::assist`).
#[derive(Component)]
pub struct TouchControls;

pub fn plugin(app: &mut App) {
    app.init_resource::<DeviceIntents>()
        .insert_resource(crate::controls::load())
        .add_systems(PreUpdate, gather.after(bevy::input::InputSystems))
        .add_systems(PostUpdate, rumble);
}

fn keys_dir(keys: &ButtonInput<KeyCode>, moves: &[Vec<KeyCode>], pressed: bool) -> Option<Dir> {
    let check = |k: &[KeyCode]| if pressed { keys.any_pressed(k.iter().copied()) } else { keys.any_just_pressed(k.iter().copied()) };
    // Latest-wins would be nicer; ponytail: fixed priority is fine for 4-way tanks.
    Dir::ALL.into_iter().zip(moves).find(|(_, k)| check(k)).map(|(d, _)| d)
}

/// Keyboard layout 1 or 2 by its `controls::ROWS` (up, down, left, right, fire, pause from `first`). Backspace is
/// always back.
fn keyboard(keys: &ButtonInput<KeyCode>, controls: &Controls, first: usize) -> Intent {
    let moves: Vec<Vec<KeyCode>> = (first..first + 4).map(|r| controls.keys(r)).collect();
    let fire = controls.keys(first + 4);
    Intent {
        dir: keys_dir(keys, &moves, true),
        fire: keys.any_pressed(fire.iter().copied()),
        fire_pressed: keys.any_just_pressed(fire.iter().copied()),
        confirm: keys.any_just_pressed(fire.iter().copied()),
        back: keys.just_pressed(KeyCode::Backspace),
        start: keys.any_just_pressed(controls.keys(first + 5)),
        pause: false,
        nav: keys_dir(keys, &moves, false),
        away: false,
        assist: false,
    }
}

/// A remote or touch controls keep the default buttons; other pads fire and pause by `controls`. A confirms and B
/// goes back on every pad, so the menus always work.
fn pad_intent(pad: &Gamepad, remote: bool, touch: bool, controls: &Controls, last_stick: &mut Option<Dir>) -> Intent {
    use GamepadButton::*;
    let dpad = [DPadUp, DPadDown, DPadLeft, DPadRight];
    let dpad_dir = Dir::ALL.into_iter().zip(dpad).find(|&(_, b)| pad.pressed(b)).map(|(d, _)| d);
    let defaults = Controls::default();
    let bound = if remote || touch { &defaults } else { controls };
    let stick = Dir::from_vec(pad.left_stick(), bound.dead_zone());
    let stick_edge = if stick != *last_stick { stick } else { None };
    *last_stick = stick;
    let (fire, start) = (bound.pad(0), bound.pad(1));
    Intent {
        dir: dpad_dir.or(stick),
        fire: fire.iter().any(|&b| pad.pressed(b)),
        fire_pressed: fire.iter().any(|&b| pad.just_pressed(b)),
        confirm: pad.just_pressed(South),
        back: pad.just_pressed(East),
        start: start.iter().any(|&b| pad.just_pressed(b)),
        pause: remote && pad.just_pressed(East),
        nav: Dir::ALL.into_iter().zip(dpad).find(|&(_, b)| pad.just_pressed(b)).map(|(d, _)| d).or(stick_edge),
        away: false,
        assist: touch,
    }
}

pub fn gather(
    keys: Res<ButtonInput<KeyCode>>,
    pads: Query<(Entity, &Gamepad, Has<TvRemote>, Has<TouchControls>)>,
    controls: Res<Controls>,
    session: Res<Session>,
    settings: Res<Settings>,
    mut sticks: Local<HashMap<Entity, Option<Dir>>>,
    mut out: ResMut<DeviceIntents>,
) {
    out.1 = menu_muted(session.slots.each_ref().map(|s| s.as_ref().map(|s| s.device)), settings.p2_menus);
    out.0.clear();
    out.0.push((Device::KeysLeft, keyboard(&keys, &controls, 2)));
    out.0.push((Device::KeysRight, keyboard(&keys, &controls, 8)));
    for (e, pad, remote, touch) in &pads {
        out.0.push((Device::Pad(e), pad_intent(pad, remote, touch, &controls, sticks.entry(e).or_default())));
    }
}

/// Gameplay `Rumble` -> the slot's controller (keyboards and vibration-off just drop it). Delayed pulses wait in
/// `later` (real time, so they play out over a pause or a screen change).
fn rumble(
    settings: Res<Settings>,
    session: Res<Session>,
    net: Res<crate::net::Net>,
    pads: Query<Entity, With<Gamepad>>,
    time: Res<Time<Real>>,
    mut later: Local<Vec<Rumble>>,
    mut events: MessageReader<Rumble>,
    mut out: MessageWriter<GamepadRumbleRequest>,
) {
    let dt = time.delta_secs();
    later.extend(events.read().copied());
    let mut due = Vec::new();
    later.retain_mut(|r| {
        r.delay -= dt;
        let wait = r.delay > 0.0;
        if !wait {
            due.push(*r);
        }
        wait
    });
    for r in &due {
        // A LAN player's own slot rumbles every local pad; the partner's slot is the other machine's business.
        let targets: Vec<Entity> = match session.slots.get(r.slot).and_then(|s| s.as_ref()).map(|s| s.device) {
            Some(Device::Pad(gamepad)) => vec![gamepad],
            Some(Device::Net(slot)) if net.me() == Some(slot) => pads.iter().collect(),
            _ => continue,
        };
        for gamepad in targets.into_iter().filter(|_| settings.vibration) {
            out.write(GamepadRumbleRequest::Add {
                gamepad,
                duration: std::time::Duration::from_secs_f32(r.secs),
                intensity: GamepadRumbleIntensity { strong_motor: r.strong, weak_motor: r.weak },
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn touch_and_pad_can_turn_while_holding_fire() {
        let controls = Controls::default();
        for touch in [true, false] {
            let mut pad = Gamepad::default();
            let mut stick = None;
            pad.digital_mut().press(GamepadButton::South);
            pad.analog_mut().set(GamepadAxis::LeftStickY, 1.);
            let first = pad_intent(&pad, false, touch, &controls, &mut stick);
            assert_eq!((first.dir, first.nav, first.assist), (Some(Dir::Up), Some(Dir::Up), touch));
            assert!(first.fire && first.fire_pressed && first.confirm);
            pad.digital_mut().clear();
            pad.analog_mut().set(GamepadAxis::LeftStickY, 0.);
            pad.analog_mut().set(GamepadAxis::LeftStickX, -1.);
            let turn = pad_intent(&pad, false, touch, &controls, &mut stick);
            assert_eq!((turn.dir, turn.nav), (Some(Dir::Left), Some(Dir::Left)));
            assert!(turn.fire && !turn.fire_pressed && !turn.confirm);
            pad.digital_mut().release(GamepadButton::South);
            pad.analog_mut().set(GamepadAxis::LeftStickX, 0.);
            let stop = pad_intent(&pad, false, touch, &controls, &mut stick);
            assert!(stop.dir.is_none() && !stop.fire);
        }
    }

    #[test]
    fn menus_answer_to_player_one_unless_p2_menus_is_on() {
        let (one, two) = (Device::KeysLeft, Device::Pad(Entity::from_raw_u32(7).unwrap()));
        assert_eq!(menu_muted([Some(one), Some(two)], false), Some(two));
        assert_eq!(menu_muted([Some(one), Some(two)], true), None);
        assert_eq!(menu_muted([None, Some(two)], false), None, "a lone player 2 still drives the menus");
        assert_eq!(menu_muted([Some(one), None], false), None);
        assert_eq!(menu_muted([Some(Device::Net(0)), Some(Device::Net(1))], false), None, "LAN menus are the lockstep's");
        let confirm = Intent { confirm: true, ..default() };
        let devices = DeviceIntents(vec![(one, Intent::default()), (two, confirm)], Some(two));
        assert!(!devices.menu().confirm && !devices.menu_get(two).confirm && devices.get(two).confirm);
    }
}
