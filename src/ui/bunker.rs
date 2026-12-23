//! The secret bunker (a combo on the title, `title::COMBO`): CHANGELOG (the game's CHANGELOG.md), OST (every music
//! track: A plays it, A again pauses / resumes, then the jukebox runs on down the list) and SOUND TEST (every sound effect). Left/right tab,
//! up/down move, B back. Getting in unlocks "Look Both Ways".
//! On hosts with `Platform::boss_test` a second combo here (`BOSS_COMBO`) shows a fourth tab, BOSSES: any district's
//! boss fight on its own (a practice run, back here after), for tuning. A B that carries that combo on doesn't leave.

use super::title::{Key, combo};
use super::*;
use crate::achieve::Record;
use crate::game::{Mode, Screen, Session, Sfx, Slot};
use crate::geom::Dir;
use crate::input::{DeviceIntents, Intent};
use crate::music::{self, Jukebox};
use crate::settings::Settings;
use std::sync::LazyLock;

const ROWS: usize = 14;
const TABS: [&str; 4] = [en("CHANGELOG"), en("OST"), en("SOUND TEST"), en("BOSSES")];
const BOSS_TAB: usize = 3;
/// Opens the BOSSES tab: left right, left right, up, down, left right, A, B, B, A.
const BOSS_COMBO: [Key; 12] = {
    use Key::*;
    let (l, r) = (Go(Dir::Left), Go(Dir::Right));
    [l, r, l, r, Go(Dir::Up), Go(Dir::Down), l, r, A, B, B, A]
};

/// The tab, and per tab the picked line and the first line shown; kept between visits (BOSSES until the game closes).
#[derive(Resource, Default)]
struct Browse {
    tab: usize,
    sel: [usize; 4],
    scroll: [usize; 4],
    /// The BOSSES tab is open (`BOSS_COMBO`, on hosts with `Platform::boss_test`).
    bosses: bool,
    keys: Vec<Key>,
}

impl Browse {
    fn tabs(&self) -> usize {
        if self.bosses { TABS.len() } else { BOSS_TAB }
    }
}

#[derive(Component)]
struct Row(usize);
#[derive(Component)]
struct TabText(usize);
#[derive(Component)]
struct Footer;

pub fn plugin(app: &mut App) {
    // `BT_TAB`: the smoke hook's tab.
    let tab = std::env::var("BT_TAB").ok().and_then(|t| t.parse().ok()).filter(|&t| t < TABS.len()).unwrap_or(0);
    // `BT_TAB=3` shows BOSSES only where the host allows it (`input` / `refresh` check `Platform::boss_test`).
    app.insert_resource(Browse { tab, bosses: tab == BOSS_TAB, ..default() })
        .add_systems(OnEnter(Screen::Bunker), spawn)
        .add_systems(OnExit(Screen::Bunker), |mut j: ResMut<Jukebox>| *j = Jukebox::default())
        .add_systems(Update, (input, refresh).chain().run_if(in_state(Screen::Bunker)));
}

/// CHANGELOG.md as screen lines, `true` = a version heading; a blank line before every version but the first.
fn changelog(md: &str) -> Vec<(bool, String)> {
    let mut out = Vec::new();
    for l in md.lines() {
        if let Some(v) = l.strip_prefix("## ") {
            if !out.is_empty() {
                out.push((false, String::new()));
            }
            out.push((true, v.to_string()));
        } else if let Some(n) = l.strip_prefix("- ") {
            out.push((false, format!("  - {n}")));
        }
    }
    out
}

static CHANGES: LazyLock<Vec<(bool, String)>> = LazyLock::new(|| changelog(include_str!("../../CHANGELOG.md")));

/// `ArmorHit` -> `ARMOR HIT`.
fn spaced(name: &str) -> String {
    name.chars()
        .enumerate()
        .flat_map(|(i, c)| (i > 0 && c.is_uppercase()).then_some(' ').into_iter().chain([c.to_ascii_uppercase()]))
        .collect()
}

/// Tab `tab`'s lines.
fn lines(tab: usize) -> Vec<String> {
    match tab {
        0 => CHANGES.iter().map(|(_, s)| s.clone()).collect(),
        1 => music::NAMES.iter().enumerate().map(|(i, (name, at))| format!("{:>2}  {name:<17} {at}", i + 1)).collect(),
        2 => crate::audio::ALL.iter().map(|s| spaced(&format!("{s:?}"))).collect(),
        _ => (1..=crate::rules::CITY_DISTRICTS).map(boss_line).collect(),
    }
}

/// A BOSSES row: the district, its boss's HP (one player / two) and the tricks it has (`rules::boss_kit`).
fn boss_line(d: usize) -> String {
    let kit = crate::rules::boss_kit(d);
    let [hp, duo] = [1, 2].map(|n| crate::rules::Rank::Boss.hp(crate::rules::EnemyKind::Basic, d, n));
    use crate::rules::Strike::*;
    let cycle = kit
        .cycle
        .iter()
        .map(|strike| match strike {
            Cross => "CROSS",
            Row => "ROW",
            Column => "COL",
            Hunt => "HUNT",
            FromLeft => "LEFT",
            FromTop => "TOP",
            FromTopLeft => "TOP+LEFT",
            FromBottomRight => "BOTTOM+RIGHT",
        })
        .collect::<Vec<_>>()
        .join(">");
    let name = crate::city_map::title(d);
    let special = ["SLAM", "HUNTERS", "MORTAR", "CHARGE", "GUNS", "PLOUGH", "RAIL", "VENOM", "PLATES", "COMMAND"][d - 1];
    let mut line = format!("{d:>2} {name:<14} HP {hp}/{duo:<3} {special} {cycle}");
    for (on, label) in [(kit.echo, " ECHO"), (kit.rage, " RAGE"), (kit.fortify, " RING")] {
        if on {
            line.push_str(label);
        }
    }
    line
}

/// First line shown so that line `sel` is on screen, moving as little as possible from `scroll`.
fn follow(scroll: usize, sel: usize) -> usize {
    scroll.min(sel).max((sel + 1).saturating_sub(ROWS))
}

fn spawn(mut commands: Commands, mut heads: Headings, mut rec: ResMut<Record>, platform: Res<crate::Platform>) {
    // Only on hosts with achievements; `achieve::mirror` saves it and tells the host.
    let found = platform.achieve.is_some() && rec.unlock("look_both_ways");
    let root = Node { row_gap: vh(1.2), ..screen_root() };
    commands.spawn((root, DespawnOnExit(Screen::Bunker))).with_children(|root| {
        root.spawn(heads.node(crate::lang::t("BUNKER"), Block::Steel, 7.0));
        if found {
            root.spawn(text(crate::lang::t("ACHIEVEMENT UNLOCKED: LOOK BOTH WAYS"), 3.0, GOLD));
        } else {
            root.spawn(text(crate::lang::t("you found the secret bunker"), 3.0, DIM));
        }
        root.spawn(Node { column_gap: vh(5), margin: UiRect::top(vh(1.0)), ..default() }).with_children(|tabs| {
            for t in 0..TABS.len() {
                tabs.spawn((text("", 3.2, DIM), TabText(t)));
            }
        });
        root.spawn((Node { width: vh(150), height: px(2), ..default() }, BackgroundColor(Color::srgb(0.28, 0.29, 0.34))));
        root.spawn(Node { flex_direction: FlexDirection::Column, width: vh(150), height: vh(ROWS as f32 * 3.4), ..default() })
            .with_children(|list| {
                for i in 0..ROWS {
                    list.spawn(Node { height: vh(3.4), ..default() }).with_child((text("", 2.6, INK), Row(i)));
                }
            });
        root.spawn((text("", 2.4, DIM), Footer));
    });
}

fn input(
    devices: Res<DeviceIntents>,
    platform: Res<crate::Platform>,
    mut session: ResMut<Session>,
    mut b: ResMut<Browse>,
    mut next: ResMut<NextState<Screen>>,
    mut sfx: MessageWriter<Sfx>,
    mut jukebox: ResMut<Jukebox>,
) {
    b.bosses &= platform.boss_test;
    let mut carried_b = false;
    if platform.boss_test && !b.bosses {
        let presses: Vec<Key> = devices
            .0
            .iter()
            .flat_map(|(_, i)| i.nav.map(Key::Go).into_iter().chain(i.confirm.then_some(Key::A)).chain(i.back.then_some(Key::B)))
            .collect();
        for k in presses {
            let n = combo(&mut b.keys, k, &BOSS_COMBO);
            if n == BOSS_COMBO.len() {
                b.bosses = true;
                b.tab = BOSS_TAB;
                sfx.write(Sfx::ExtraLife);
                return;
            }
            carried_b |= k == Key::B && n > 0;
        }
    }
    let i: Intent = devices.menu();
    if i.back && !carried_b {
        sfx.write(Sfx::MenuMove);
        next.set(Screen::Title);
        return;
    }
    let tabs = b.tabs();
    b.tab = b.tab.min(tabs - 1);
    let t = b.tab;
    let n = lines(t).len();
    let before = (t, b.sel[t], b.scroll[t]);
    match (i.nav, t) {
        (Some(Dir::Left), _) => b.tab = (t + tabs - 1) % tabs,
        (Some(Dir::Right), _) => b.tab = (t + 1) % tabs,
        // The changelog only scrolls; the lists move a cursor and the view follows it.
        (Some(Dir::Up), 0) => b.scroll[0] = b.scroll[0].saturating_sub(1),
        (Some(Dir::Down), 0) => b.scroll[0] = (b.scroll[0] + 1).min(n.saturating_sub(ROWS)),
        (Some(Dir::Up), _) => b.sel[t] = (b.sel[t] + n - 1) % n,
        (Some(Dir::Down), _) => b.sel[t] = (b.sel[t] + 1) % n,
        _ => {}
    }
    if t > 0 {
        b.scroll[t] = follow(b.scroll[t], b.sel[t]);
    }
    if (b.tab, b.sel[t], b.scroll[t]) != before {
        sfx.write(Sfx::MenuMove);
    }
    if i.confirm {
        match t {
            1 => jukebox.press(b.sel[1]),
            2 => {
                sfx.write(crate::audio::ALL[b.sel[2]]);
            }
            _ => {}
        }
    }
    if t == BOSS_TAB {
        boss_fight(&devices, &mut session, b.sel[BOSS_TAB] + 1, &mut next, &mut sfx);
    }
}

/// BOSSES: A from a device that hasn't joined takes a free player slot; A from a joined one starts district `d`'s
/// boss fight as a practice run (no board, unlocks or achievements; back to the bunker after).
fn boss_fight(devices: &DeviceIntents, session: &mut Session, d: usize, next: &mut NextState<Screen>, sfx: &mut MessageWriter<Sfx>) {
    let mut go = false;
    for &(dev, _) in devices.0.iter().filter(|(_, i)| i.confirm) {
        if session.slots.iter().flatten().any(|s| s.device == dev) {
            go = true;
        } else if let Some(free) = session.slots.iter_mut().find(|s| s.is_none()) {
            *free = Some(Slot::new(dev));
            sfx.write(Sfx::MenuPick);
        }
    }
    if go {
        for s in session.slots.iter_mut() {
            *s = s.take().map(|s| Slot::new(s.device));
        }
        session.mode = Mode::City;
        session.stage = d;
        session.practice = true;
        session.log.clear();
        sfx.write(Sfx::MenuPick);
        next.set(Screen::Stage);
    }
}

fn refresh(
    b: Res<Browse>,
    session: Res<Session>,
    platform: Res<crate::Platform>,
    jukebox: Res<Jukebox>,
    settings: Res<Settings>,
    mut rows: Query<(&Row, &mut Text, &mut TextColor), (Without<TabText>, Without<Footer>)>,
    mut tabs: Query<(&TabText, &mut Text, &mut TextColor), Without<Footer>>,
    mut footer: Query<&mut Text, With<Footer>>,
) {
    let t = b.tab;
    let all = lines(t);
    for (row, mut s, mut color) in &mut rows {
        let i = b.scroll[t] + row.0;
        let Some(line) = all.get(i) else {
            set_text(&mut s, String::new());
            continue;
        };
        let (picked, playing) = (t > 0 && i == b.sel[t], t == 1 && jukebox.0 == Some(i));
        let mark = if picked {
            "> "
        } else if t > 0 {
            "  "
        } else {
            ""
        };
        let state = match (playing, jukebox.1) {
            (false, _) => String::new(),
            (true, false) => format!("   {}", crate::lang::t("PLAYING")),
            (true, true) => format!("   {}", crate::lang::t("PAUSED")),
        };
        set_text(&mut s, format!("{mark}{line}{state}"));
        color.0 = match t {
            0 if CHANGES[i].0 => GOLD,
            0 => INK,
            _ if playing => GOLD,
            _ if picked => INK,
            _ => DIM,
        };
    }
    for (tab, mut s, mut color) in &mut tabs {
        let shown = tab.0 < b.tabs() && (tab.0 != BOSS_TAB || platform.boss_test);
        set_text(&mut s, if shown { menu_label(tab.0 == t, crate::lang::t(TABS[tab.0])) } else { String::new() });
        color.0 = if tab.0 == t { GOLD } else { DIM };
    }
    if let Ok(mut s) = footer.single_mut() {
        let hint = match t {
            0 => crate::lang::t("up/down  scroll      left/right  tab      B  back"),
            1 if settings.music == 0 => crate::lang::t("MUSIC is off in SETTINGS - turn it up to listen"),
            1 => crate::lang::t("A  play / pause      up/down  pick      left/right  tab      B  back"),
            2 => crate::lang::t("A  play      up/down  pick      left/right  tab      B  back"),
            _ if session.players() == 0 => crate::lang::t("press A to join, then A to fight      B  back"),
            _ if session.players() == 1 => crate::lang::t("A  fight      2nd player: A to join      B  back"),
            _ => crate::lang::t("A  fight (2 players)      up/down  pick      B  back"),
        };
        set_text(&mut s, hint.into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changelog_reads_versions_and_notes() {
        let l = changelog("# Changelog\n\nintro\n\n## 0.2.0 (x)\n- b\n\n## 0.1.0 (y)\n- a\n");
        assert_eq!(
            l,
            [
                (true, "0.2.0 (x)".into()),
                (false, "  - b".into()),
                (false, String::new()),
                (true, "0.1.0 (y)".into()),
                (false, "  - a".into())
            ]
        );
        let top = CHANGES.iter().find(|l| l.0).unwrap();
        assert!(top.1.starts_with(env!("CARGO_PKG_VERSION")), "CHANGELOG.md opens with this version: {}", top.1);
        assert!(CHANGES.iter().all(|(_, s)| s.len() <= 92), "notes fit a row");
    }

    #[test]
    fn lists_follow_the_cursor() {
        assert_eq!(follow(0, 5), 0);
        assert_eq!(follow(0, ROWS), 1, "one past the bottom scrolls one");
        assert_eq!(follow(10, 3), 3, "above the top jumps up to it");
        assert_eq!(follow(5, 23), 23 + 1 - ROWS, "wrapping to the end shows the end");
        assert_eq!(spaced("ArmorHit"), "ARMOR HIT");
        assert_eq!(lines(1).len(), 33);
    }

    #[test]
    fn the_boss_combo_opens_on_its_last_press_and_its_b_presses_are_part_of_it() {
        let mut keys = Vec::new();
        let n: Vec<usize> = BOSS_COMBO.iter().map(|&k| combo(&mut keys, k, &BOSS_COMBO)).collect();
        assert_eq!(n, (1..=BOSS_COMBO.len()).collect::<Vec<_>>(), "each press carries it on, the last finishes it");
        keys.clear();
        assert_eq!(combo(&mut keys, Key::B, &BOSS_COMBO), 0, "a plain B leaves the bunker");
        assert_eq!(lines(BOSS_TAB).len(), crate::rules::CITY_DISTRICTS);
        assert!(boss_line(10).contains("CROSS>BOTTOM+RIGHT>CROSS>TOP+LEFT") && !boss_line(1).contains("ECHO"));
        assert!(lines(BOSS_TAB).iter().all(|l| l.len() <= 92), "rows fit");
    }
}
