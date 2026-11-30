//! Rebindable controls (SETTINGS -> CONTROLS), saved to `controls.txt` next to `settings.txt`: the pad's FIRE and
//! PAUSE buttons, and each keyboard layout's moves, FIRE and PAUSE. Menus keep A / B on a pad and Backspace on the
//! keyboard whatever is bound, so nobody can lock themselves out. Pure apart from `load` / `save`.

use bevy::input::gamepad::GamepadButton;
use bevy::prelude::*;

/// One bindable input.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Bind {
    Key(KeyCode),
    Pad(GamepadButton),
}

/// The rows of the CONTROLS screen, in order: (group, action). Group 0 = any pad, 1 / 2 = keyboard layout.
pub const ROWS: [(usize, &str); 14] = [
    (0, "FIRE"),
    (0, "PAUSE"),
    (1, "UP"),
    (1, "DOWN"),
    (1, "LEFT"),
    (1, "RIGHT"),
    (1, "FIRE"),
    (1, "PAUSE"),
    (2, "UP"),
    (2, "DOWN"),
    (2, "LEFT"),
    (2, "RIGHT"),
    (2, "FIRE"),
    (2, "PAUSE"),
];
pub const GROUPS: [&str; 3] = ["CONTROLLER", "KEYS 1", "KEYS 2"];

/// Bindings per row of `ROWS`.
#[derive(Resource, Clone, PartialEq, Debug)]
pub struct Controls(pub Vec<Vec<Bind>>);

impl Default for Controls {
    fn default() -> Self {
        use Bind::{Key, Pad};
        use GamepadButton::*;
        use KeyCode::*;
        Controls(vec![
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
        ])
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
        (LeftThumb, "LS"),
        (RightThumb, "RS"),
    ]
};

/// Keys that can be bound. ponytail: a fixed list (letters, digits, arrows, numpad, the usual modifiers); add a key
/// here if someone misses it.
const KEYS: [KeyCode; 68] = {
    use KeyCode::*;
    [
        KeyA,
        KeyB,
        KeyC,
        KeyD,
        KeyE,
        KeyF,
        KeyG,
        KeyH,
        KeyI,
        KeyJ,
        KeyK,
        KeyL,
        KeyM,
        KeyN,
        KeyO,
        KeyP,
        KeyQ,
        KeyR,
        KeyS,
        KeyT,
        KeyU,
        KeyV,
        KeyW,
        KeyX,
        KeyY,
        KeyZ,
        Digit0,
        Digit1,
        Digit2,
        Digit3,
        Digit4,
        Digit5,
        Digit6,
        Digit7,
        Digit8,
        Digit9,
        ArrowUp,
        ArrowDown,
        ArrowLeft,
        ArrowRight,
        Space,
        Enter,
        Escape,
        Tab,
        ShiftLeft,
        ShiftRight,
        ControlLeft,
        ControlRight,
        AltLeft,
        AltRight,
        Numpad0,
        Numpad1,
        Numpad2,
        Numpad3,
        Numpad4,
        Numpad5,
        Numpad6,
        Numpad7,
        Numpad8,
        Numpad9,
        NumpadEnter,
        Comma,
        Period,
        Slash,
        Semicolon,
        Quote,
        BracketLeft,
        BracketRight,
    ]
};

impl Bind {
    /// Bindable at all (the capture ignores anything else).
    pub fn known(self) -> bool {
        match self {
            Bind::Key(k) => KEYS.contains(&k),
            Bind::Pad(b) => PAD.iter().any(|(p, _)| *p == b),
        }
    }

    /// Short name on screen: "A", "RT", "W", "SPACE", "UP", "NUMPAD0".
    pub fn name(self) -> String {
        match self {
            Bind::Pad(b) => PAD.iter().find(|(p, _)| *p == b).map_or("?", |(_, n)| n).to_string(),
            Bind::Key(k) => {
                let s = format!("{k:?}");
                ["Key", "Digit", "Arrow"]
                    .iter()
                    .fold(s, |s, p| s.strip_prefix(p).map_or(s.clone(), str::to_string))
                    .to_uppercase()
                    .replace("CONTROL", "CTRL")
                    .replace("NUMPAD", "NUM")
                    .replace("ESCAPE", "ESC")
            }
        }
    }

    /// The word in `controls.txt` (the enum name).
    fn word(self) -> String {
        match self {
            Bind::Key(k) => format!("{k:?}"),
            Bind::Pad(b) => format!("{b:?}"),
        }
    }

    fn from_word(w: &str) -> Option<Bind> {
        KEYS.iter().map(|&k| Bind::Key(k)).chain(PAD.iter().map(|&(b, _)| Bind::Pad(b))).find(|b| b.word() == w)
    }
}

impl Controls {
    /// Row `r`'s bindings as names: "A X RB RT".
    pub fn names(&self, r: usize) -> String {
        self.0[r].iter().map(|b| b.name()).collect::<Vec<_>>().join(" ")
    }

    pub fn keys(&self, r: usize) -> Vec<KeyCode> {
        self.0[r].iter().filter_map(|b| if let Bind::Key(k) = b { Some(*k) } else { None }).collect()
    }

    pub fn pad(&self, r: usize) -> Vec<GamepadButton> {
        self.0[r].iter().filter_map(|b| if let Bind::Pad(p) = b { Some(*p) } else { None }).collect()
    }

    /// Bind row `r` to `b` alone. Another row of the same device (pad rows, or either keyboard layout: one keyboard)
    /// that had `b` gets `r`'s old first binding instead, so no action is left without one.
    pub fn bind(&mut self, r: usize, b: Bind) {
        let old = self.0[r].first().copied();
        let pad = |i: usize| ROWS[i].0 == 0;
        for i in (0..ROWS.len()).filter(|&i| i != r && pad(i) == pad(r)) {
            if let Some(at) = self.0[i].iter().position(|x| *x == b) {
                match old.filter(|o| !self.0[i].contains(o)) {
                    Some(o) => self.0[i][at] = o,
                    None => _ = self.0[i].remove(at),
                }
            }
        }
        self.0[r] = vec![b];
    }

    /// `row=Word Word` lines; a missing or bad row keeps its default.
    pub fn parse(text: &str) -> Self {
        let mut c = Controls::default();
        for (k, v) in text.lines().filter_map(|l| l.split_once('=')) {
            let binds: Vec<Bind> = v.split_whitespace().filter_map(Bind::from_word).collect();
            if let Some(r) = k.trim().parse::<usize>().ok().filter(|&r| r < ROWS.len() && !binds.is_empty()) {
                c.0[r] = binds;
            }
        }
        c
    }

    pub fn serialize(&self) -> String {
        self.0.iter().enumerate().map(|(r, b)| format!("{r}={}\n", b.iter().map(|b| b.word()).collect::<Vec<_>>().join(" "))).collect()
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

    #[test]
    fn controls_round_trip_and_bad_lines_keep_defaults() {
        let mut c = Controls::default();
        c.bind(0, Bind::Pad(GamepadButton::RightTrigger2));
        c.bind(2, Bind::Key(KeyCode::KeyI));
        assert_eq!(Controls::parse(&c.serialize()), c);
        let bad = Controls::parse("0=Nonsense\n99=KeyW\n1=\n");
        assert_eq!(bad, Controls::default());
    }

    #[test]
    fn binding_a_taken_input_swaps_it_and_never_leaves_a_row_empty() {
        let mut c = Controls::default();
        c.bind(2, Bind::Key(KeyCode::KeyS)); // KEYS 1 UP takes S from DOWN
        assert_eq!(c.keys(2), [KeyCode::KeyS]);
        assert_eq!(c.keys(3), [KeyCode::KeyW], "DOWN got UP's old key");
        c.bind(1, Bind::Pad(GamepadButton::South)); // pad PAUSE takes A from FIRE
        assert_eq!(c.pad(0), [GamepadButton::Start, GamepadButton::West, GamepadButton::RightTrigger, GamepadButton::RightTrigger2]);
        c.bind(6, Bind::Key(KeyCode::Enter)); // KEYS 1 FIRE takes Enter from KEYS 2 FIRE (same keyboard)
        assert_eq!(c.keys(12), [KeyCode::Space, KeyCode::NumpadEnter, KeyCode::ControlRight, KeyCode::Numpad0]);
        assert!(c.0.iter().all(|r| !r.is_empty()));
        // Pads and keys never touch each other.
        c.bind(0, Bind::Pad(GamepadButton::North));
        assert_eq!(c.keys(6), [KeyCode::Enter]);
    }

    #[test]
    fn names_read_short() {
        assert_eq!(Controls::default().names(0), "A X RB RT");
        assert_eq!(Controls::default().names(8), "UP");
        assert_eq!(Bind::Key(KeyCode::KeyW).name(), "W");
        assert_eq!(Bind::Key(KeyCode::Digit7).name(), "7");
        assert_eq!(Bind::Key(KeyCode::ControlRight).name(), "CTRLRIGHT");
        assert!(!Bind::Pad(GamepadButton::DPadUp).known(), "the D-pad stays movement");
    }
}
