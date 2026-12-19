//! Rebindable controls (SETTINGS -> CONTROLS), saved to `controls.txt` next to `settings.txt`: the pads' FIRE and
//! PAUSE, and each keyboard layout's moves, FIRE and PAUSE, each with up to `MAX_BINDS` buttons or keys, plus the pads'
//! left-stick dead zone. Menus keep
//! A / B on a pad and Backspace on the keyboard whatever is bound, so nobody can lock themselves out. Pure apart
//! from `load` / `save`.

use crate::lang::en;
use bevy::input::gamepad::GamepadButton;
use bevy::prelude::*;

/// One bindable input.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Bind {
    Key(KeyCode),
    Pad(GamepadButton),
}

/// The bindable actions, in order: (group, action). Group 0 = every pad, 1 / 2 = keyboard layout.
pub const ROWS: [(usize, &str); 14] = [
    (0, en("FIRE")),
    (0, en("PAUSE")),
    (1, en("UP")),
    (1, en("DOWN")),
    (1, en("LEFT")),
    (1, en("RIGHT")),
    (1, en("FIRE")),
    (1, en("PAUSE")),
    (2, en("UP")),
    (2, en("DOWN")),
    (2, en("LEFT")),
    (2, en("RIGHT")),
    (2, en("FIRE")),
    (2, en("PAUSE")),
];
pub const GROUPS: [&str; 3] = [en("CONTROLLER"), en("KEYS 1"), en("KEYS 2")];
/// Buttons or keys per action at most (the defaults' longest is 4).
pub const MAX_BINDS: usize = 4;

/// Left-stick dead zone in percent of full tilt: default (the old fixed 0.5), range and step on the CONTROLS screen.
pub const DEAD_ZONE: u8 = 50;
pub const DEAD_ZONE_MIN: u8 = 15;
pub const DEAD_ZONE_MAX: u8 = 90;
pub const DEAD_ZONE_STEP: u8 = 5;

/// Bindings per action of `ROWS` (never empty), then the pads' left-stick dead zone in percent.
#[derive(Resource, Clone, PartialEq, Eq, Debug, Hash)]
pub struct Controls(pub Vec<Vec<Bind>>, pub u8);

impl Default for Controls {
    fn default() -> Self {
        use Bind::{Key, Pad};
        use GamepadButton::*;
        use KeyCode::*;
        Controls(
            vec![
                vec![Pad(South), Pad(West), Pad(RightTrigger), Pad(RightTrigger2)],
                vec![Pad(Start)],
                vec![Key(KeyW)],
                vec![Key(KeyS)],
                vec![Key(KeyA)],
                vec![Key(KeyD)],
                vec![Key(Space), Key(KeyF)],
                vec![Key(Escape)],
                vec![Key(ArrowUp)],
                vec![Key(ArrowDown)],
                vec![Key(ArrowLeft)],
                vec![Key(ArrowRight)],
                vec![Key(Enter), Key(NumpadEnter), Key(ControlRight), Key(Numpad0)],
                vec![Key(Escape)],
            ],
            DEAD_ZONE,
        )
    }
}

/// Pad buttons that can be bound, with their names on screen (Xbox letters). The D-pad stays movement.
const PAD: [(GamepadButton, &str); 12] = {
    use GamepadButton::*;
    [
        (South, "A"),
        (East, "B"),
        (West, "X"),
        (North, "Y"),
        (LeftTrigger, "LB"),
        (RightTrigger, "RB"),
        (LeftTrigger2, "LT"),
        (RightTrigger2, "RT"),
        (Select, "SELECT"),
        (Start, "START"),
        (LeftThumb, "L STICK"),
        (RightThumb, "R STICK"),
    ]
};

/// Keys that can be bound besides letters and digits, with their names on screen. ponytail: a fixed list; add a
/// key here if someone misses it. Backspace is left out on purpose: it is always back (and cancels a capture).
const KEYS: [(KeyCode, &str); 32] = {
    use KeyCode::*;
    [
        (ArrowUp, "UP"),
        (ArrowDown, "DOWN"),
        (ArrowLeft, "LEFT"),
        (ArrowRight, "RIGHT"),
        (Space, "SPACE"),
        (Enter, "ENTER"),
        (Escape, "ESC"),
        (Tab, "TAB"),
        (ShiftLeft, "L SHIFT"),
        (ShiftRight, "R SHIFT"),
        (ControlLeft, "L CTRL"),
        (ControlRight, "R CTRL"),
        (AltLeft, "L ALT"),
        (AltRight, "R ALT"),
        (Numpad0, "NUM 0"),
        (Numpad1, "NUM 1"),
        (Numpad2, "NUM 2"),
        (Numpad3, "NUM 3"),
        (Numpad4, "NUM 4"),
        (Numpad5, "NUM 5"),
        (Numpad6, "NUM 6"),
        (Numpad7, "NUM 7"),
        (Numpad8, "NUM 8"),
        (Numpad9, "NUM 9"),
        (NumpadEnter, "NUM ENTER"),
        (Comma, ","),
        (Period, "."),
        (Slash, "/"),
        (Semicolon, ";"),
        (Quote, "'"),
        (BracketLeft, "["),
        (BracketRight, "]"),
    ]
};

impl Bind {
    /// Letters and digits: "W", "7"; else the `KEYS` / `PAD` name. `None` = not bindable.
    fn label(self) -> Option<String> {
        match self {
            Bind::Pad(b) => PAD.iter().find(|(p, _)| *p == b).map(|(_, n)| n.to_string()),
            Bind::Key(k) => KEYS.iter().find(|(x, _)| *x == k).map(|(_, n)| n.to_string()).or_else(|| {
                let s = format!("{k:?}");
                s.strip_prefix("Key").or_else(|| s.strip_prefix("Digit")).filter(|c| c.len() == 1).map(str::to_string)
            }),
        }
    }

    /// Bindable at all (the capture ignores anything else).
    pub fn known(self) -> bool {
        self.label().is_some()
    }

    /// Short name on screen: "A", "RT", "W", "SPACE", "R CTRL".
    pub fn name(self) -> String {
        self.label().unwrap_or_else(|| "?".into())
    }

    /// The word in `controls.txt` (the enum name).
    fn word(self) -> String {
        match self {
            Bind::Key(k) => format!("{k:?}"),
            Bind::Pad(b) => format!("{b:?}"),
        }
    }

    fn from_word(w: &str) -> Option<Bind> {
        let pads = PAD.iter().map(|&(b, _)| Bind::Pad(b));
        let named = KEYS.iter().map(|&(k, _)| Bind::Key(k));
        use KeyCode::*;
        let plain = [
            KeyA, KeyB, KeyC, KeyD, KeyE, KeyF, KeyG, KeyH, KeyI, KeyJ, KeyK, KeyL, KeyM, KeyN, KeyO, KeyP, KeyQ, KeyR, KeyS, KeyT, KeyU,
            KeyV, KeyW, KeyX, KeyY, KeyZ, Digit0, Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9,
        ]
        .map(Bind::Key);
        pads.chain(named).chain(plain).find(|b| b.word() == w)
    }
}

/// Why a change was refused.
#[derive(PartialEq, Debug)]
pub enum Refused {
    /// Taking the input would leave this action (a `ROWS` index) with nothing.
    OnlyBindingOf(usize),
    /// The action already has `MAX_BINDS`.
    Full,
    /// The last binding of an action can't go.
    Last,
}

impl Controls {
    pub fn keys(&self, r: usize) -> Vec<KeyCode> {
        self.0[r].iter().filter_map(|b| if let Bind::Key(k) = b { Some(*k) } else { None }).collect()
    }

    pub fn pad(&self, r: usize) -> Vec<GamepadButton> {
        self.0[r].iter().filter_map(|b| if let Bind::Pad(p) = b { Some(*p) } else { None }).collect()
    }

    /// Put `b` on action `r`: in place of binding `slot`, or added after the others (`None`). Another action of the
    /// same device (the pad actions, or both keyboard layouts: one keyboard) that has `b` gets the replaced binding
    /// in its place, or just loses `b` when adding; refused if that would leave it with nothing.
    pub fn set(&mut self, r: usize, slot: Option<usize>, b: Bind) -> Result<(), Refused> {
        if self.0[r].contains(&b) {
            return Ok(());
        }
        if slot.is_none() && self.0[r].len() >= MAX_BINDS {
            return Err(Refused::Full);
        }
        let old = slot.and_then(|i| self.0[r].get(i).copied());
        let pad = |i: usize| ROWS[i].0 == 0;
        let mut next = self.clone();
        for i in (0..ROWS.len()).filter(|&i| i != r && pad(i) == pad(r)) {
            let Some(at) = next.0[i].iter().position(|x| *x == b) else { continue };
            match old.filter(|o| !next.0[i].contains(o)) {
                Some(o) => next.0[i][at] = o,
                None => _ = next.0[i].remove(at),
            }
            if next.0[i].is_empty() {
                return Err(Refused::OnlyBindingOf(i));
            }
        }
        match slot.filter(|&i| i < next.0[r].len()) {
            Some(i) => next.0[r][i] = b,
            None => next.0[r].push(b),
        }
        *self = next;
        Ok(())
    }

    /// Dead zone as a stick length (0..1).
    pub fn dead_zone(&self) -> f32 {
        f32::from(self.1) / 100.0
    }

    /// One step up (`true`) or down, within range.
    pub fn step_dead_zone(&mut self, up: bool) {
        let d = if up { self.1.saturating_add(DEAD_ZONE_STEP) } else { self.1.saturating_sub(DEAD_ZONE_STEP) };
        self.1 = d.clamp(DEAD_ZONE_MIN, DEAD_ZONE_MAX);
    }

    /// Drop binding `i` of action `r`, unless it is the last one.
    pub fn remove(&mut self, r: usize, i: usize) -> Result<(), Refused> {
        if self.0[r].len() <= 1 {
            return Err(Refused::Last);
        }
        let last = self.0[r].len() - 1;
        self.0[r].remove(i.min(last));
        Ok(())
    }

    /// Back to the defaults for one group (pad, keys 1, keys 2).
    pub fn reset_group(&mut self, g: usize) {
        let d = Controls::default();
        for r in (0..ROWS.len()).filter(|&r| ROWS[r].0 == g) {
            self.0[r] = d.0[r].clone();
        }
        if g == 0 {
            self.1 = d.1;
        }
    }

    /// `row=Word Word` lines and `dz=N`; a missing or bad row keeps its default.
    pub fn parse(text: &str) -> Self {
        let mut c = Controls::default();
        for (k, v) in text.lines().filter_map(|l| l.split_once('=')) {
            if k.trim() == "dz" {
                c.1 = v.trim().parse().unwrap_or(DEAD_ZONE).clamp(DEAD_ZONE_MIN, DEAD_ZONE_MAX);
                continue;
            }
            let mut binds: Vec<Bind> = v.split_whitespace().filter_map(Bind::from_word).collect();
            binds.dedup();
            binds.truncate(MAX_BINDS);
            if let Some(r) = k.trim().parse::<usize>().ok().filter(|&r| r < ROWS.len() && !binds.is_empty()) {
                c.0[r] = binds;
            }
        }
        c
    }

    pub fn serialize(&self) -> String {
        let rows: String =
            self.0.iter().enumerate().map(|(r, b)| format!("{r}={}\n", b.iter().map(|b| b.word()).collect::<Vec<_>>().join(" "))).collect();
        format!("{rows}dz={}\n", self.1)
    }
}

fn path() -> Option<std::path::PathBuf> {
    crate::settings::data_file("controls.txt")
}

pub fn load() -> Controls {
    path().and_then(|p| std::fs::read_to_string(p).ok()).map(|t| Controls::parse(&t)).unwrap_or_default()
}

/// Best effort, like the settings.
pub fn save(c: &Controls) {
    let Some(p) = path() else { return };
    if let Err(e) = p.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| std::fs::write(&p, c.serialize())) {
        warn!("could not save controls to {}: {e}", p.display());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Bind::{Key, Pad};
    use GamepadButton::*;
    use KeyCode::*;

    #[test]
    fn controls_round_trip_and_bad_lines_keep_defaults() {
        let mut c = Controls::default();
        c.set(0, Some(0), Pad(North)).unwrap();
        c.set(2, None, Key(KeyI)).unwrap();
        assert_eq!(Controls::parse(&c.serialize()), c);
        assert_eq!(Controls::parse("0=Nonsense\n99=KeyW\n1=\n"), Controls::default());
        assert_eq!(Controls::parse("1=Start Start North").0[1], [Pad(Start), Pad(North)], "duplicates dropped");
    }

    #[test]
    fn dead_zone_saves_steps_within_range_and_resets_with_the_pad() {
        let mut c = Controls::default();
        assert_eq!(c.dead_zone(), 0.5);
        c.step_dead_zone(true);
        assert_eq!(Controls::parse(&c.serialize()).1, 55);
        assert_eq!(Controls::parse("dz=3").1, DEAD_ZONE_MIN);
        assert_eq!(Controls::parse("dz=junk").1, DEAD_ZONE);
        (0..20).for_each(|_| c.step_dead_zone(true));
        assert_eq!(c.1, DEAD_ZONE_MAX);
        c.reset_group(1);
        assert_eq!(c.1, DEAD_ZONE_MAX, "keys reset leaves the pad alone");
        c.reset_group(0);
        assert_eq!(c.1, DEAD_ZONE);
    }

    #[test]
    fn actions_take_several_bindings() {
        let mut c = Controls::default();
        c.set(6, None, Key(KeyJ)).unwrap(); // KEYS 1 FIRE: Space, F, J
        assert_eq!(c.keys(6), [Space, KeyF, KeyJ]);
        c.set(6, Some(1), Key(KeyK)).unwrap(); // F -> K
        assert_eq!(c.keys(6), [Space, KeyK, KeyJ]);
        c.remove(6, 0).unwrap();
        assert_eq!(c.keys(6), [KeyK, KeyJ]);
        c.set(6, None, Key(KeyL)).unwrap();
        c.set(6, None, Key(KeyM)).unwrap();
        assert_eq!(c.set(6, None, Key(KeyN)), Err(Refused::Full));
        assert_eq!(c.remove(2, 0), Err(Refused::Last), "UP keeps its one key");
        assert_eq!(c.set(6, None, Key(KeyK)), Ok(()), "already there: nothing changes");
        assert_eq!(c.keys(6), [KeyK, KeyJ, KeyL, KeyM]);
    }

    #[test]
    fn a_taken_input_moves_over_without_leaving_an_action_empty() {
        let mut c = Controls::default();
        // Replacing: UP's W becomes S, so DOWN gets W in return.
        c.set(2, Some(0), Key(KeyS)).unwrap();
        assert_eq!((c.keys(2), c.keys(3)), (vec![KeyS], vec![KeyW]));
        // Adding: FIRE 1 takes Enter from FIRE 2 (one keyboard), which keeps its other keys.
        c.set(6, None, Key(Enter)).unwrap();
        assert_eq!(c.keys(12), [NumpadEnter, ControlRight, Numpad0]);
        // Adding a key that is another action's only one is refused.
        assert_eq!(c.set(6, None, Key(KeyA)), Err(Refused::OnlyBindingOf(4)));
        assert_eq!(c.keys(4), [KeyA]);
        // Pads and keys never touch each other; pad PAUSE taking A leaves FIRE its other three.
        c.set(1, None, Pad(South)).unwrap();
        assert_eq!(c.pad(0), [West, RightTrigger, RightTrigger2]);
        assert_eq!(c.keys(6), [Space, KeyF, Enter]);
    }

    #[test]
    fn reset_touches_one_group() {
        let mut c = Controls::default();
        c.set(0, Some(0), Pad(North)).unwrap();
        c.set(2, Some(0), Key(KeyI)).unwrap();
        c.reset_group(1);
        assert_eq!(c.keys(2), [KeyW]);
        assert_eq!(c.pad(0)[0], North);
    }

    #[test]
    fn names_read_short() {
        assert_eq!(Key(KeyW).name(), "W");
        assert_eq!(Key(Digit7).name(), "7");
        assert_eq!(Key(ControlRight).name(), "R CTRL");
        assert_eq!(Key(NumpadEnter).name(), "NUM ENTER");
        assert_eq!(Pad(RightTrigger2).name(), "RT");
        assert!(!Pad(DPadUp).known(), "the D-pad stays movement");
        assert!(!Key(Backspace).known(), "Backspace is always back");
    }
}
