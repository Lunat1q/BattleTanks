//! One team report per district. Both peers choose the same destination before any local post-game screens.
use super::screens::{ScreenTime, advance_pressed};
use super::*;
use crate::achieve::Record;
use crate::game::{Mode, Screen, Session, Sfx};
use crate::input::DeviceIntents;
use crate::scores::{Best, clock_text, keep_best};

#[derive(Component)]
struct Action(bool);

pub(super) fn in_city(session: Res<Session>) -> bool {
    session.mode == Mode::City
}

pub fn plugin(app: &mut App) {
    app.init_resource::<ScreenTime>()
        .add_systems(OnEnter(Screen::GameOver), spawn.run_if(in_city).before(keep_best))
        .add_systems(OnEnter(Screen::Results), spawn.run_if(in_city).before(keep_best))
        .add_systems(
            Update,
            input.run_if(in_city).run_if(|state: Res<State<Screen>>| matches!(state.get(), Screen::Results | Screen::GameOver)),
        );
}

fn encouragement(stage: usize, hp: Option<u32>) -> &'static str {
    match (stage, matches!(hp, Some(1..=10))) {
        (1..=3, true) => t("SO CLOSE, SOLDIER!"),
        (1..=3, false) => t("BACK IN THE TANK, SOLDIER!"),
        (4..=6, true) => t("SO CLOSE, SERGEANT!"),
        (4..=6, false) => t("REGROUP, SERGEANT!"),
        (7..=9, true) => t("SO CLOSE, COMMANDER!"),
        (7..=9, false) => t("YOUR ORDERS, COMMANDER?"),
        (_, true) => t("SO CLOSE, GENERAL!"),
        (_, false) => t("ONE LAST PUSH, GENERAL!"),
    }
}

fn comparison(time: u32, best: u32) -> String {
    let sign = match time.cmp(&best) {
        std::cmp::Ordering::Less => "-",
        std::cmp::Ordering::Equal => "=",
        std::cmp::Ordering::Greater => "+",
    };
    format!("{}   {sign}{}", tf("BEST {}", &[&clock_text(best)]), clock_text(time.abs_diff(best)))
}

fn spawn(
    mut commands: Commands,
    mut session: ResMut<Session>,
    state: Res<State<Screen>>,
    mut time: ResMut<ScreenTime>,
    gfx: Res<crate::gfx::Gfx>,
    best: Res<Best>,
    settings: Res<crate::settings::Settings>,
    mut heads: Headings,
) {
    time.0 = 0.;
    let won = *state.get() == Screen::Results;
    session.retry_city = !won;
    let n = session.stage;
    let report = session.report;
    let finale = won && session.city_finale();
    let mut layout = screen_root();
    if finale {
        layout.row_gap = vh(0.55);
    }
    commands.spawn((layout, DespawnOnExit(*state.get()))).with_children(|root| {
        let name = crate::city_map::title(n);
        if finale {
            root.spawn(heads.node_in(t("CITY LIBERATED"), Block::Gold, 6.5, 104.));
            super::finale::scene(root, &gfx, false);
            let difficulty = if settings.easy_mode { t("EASY") } else { t("NORMAL") };
            root.spawn(text(format!("{name}   {}P   {difficulty}", session.players()), 3.5, INK));
        } else {
            let heading = if won { tf("DISTRICT {} CLEAR", &[&n]) } else { t("MISSION FAILED").to_owned() };
            root.spawn(heads.node(&heading, if won { Block::Steel } else { Block::Brick }, 7.5));
            root.spawn(text(if won { name.to_owned() } else { format!("{}   {name}", tf("DISTRICT {}", &[&n])) }, 4., INK));
        }
        let mut stats = Vec::new();
        if won {
            let tenths = session.log.last().map_or(0, |l| l.tenths);
            root.spawn(text(format!("{}   {}", t("TIME"), clock_text(tenths)), 6., GOLD));
            if let Some(old) = best.city_time(settings.easy_mode, session.players(), n) {
                root.spawn(text(comparison(tenths, old), 3.4, if tenths < old { GREEN } else { DIM }));
            }
            let [turrets, minis, boss] = report.big;
            stats.extend([
                (t("TURRETS"), turrets.to_string()),
                (t("MINI-BOSSES"), minis.to_string()),
                (t("BOSS"), boss.to_string()),
                (t("SECRETS"), format!("{}/3", report.secrets)),
                (t("TANKS LOST"), report.lost.to_string()),
            ]);
        } else {
            let progress = if report.boss_hp.is_some() { t("BOSS REACHED").to_owned() } else { format!("{}%", report.progress) };
            stats.push((t("DISTRICT PROGRESS"), progress));
            stats.push((t("ENEMIES DESTROYED"), report.destroyed.to_string()));
            if let Some(hp) = report.boss_hp {
                stats.push((t("BOSS HEALTH LEFT"), format!("{hp}%")));
            }
        }
        root.spawn((
            Node {
                width: vh(100),
                padding: UiRect::axes(vh(4), vh(2)),
                flex_direction: FlexDirection::Column,
                row_gap: vh(0.6),
                ..default()
            },
            BackgroundColor(Color::srgb(0.065, 0.075, 0.10)),
        ))
        .with_children(|panel| {
            for (label, value) in stats {
                panel
                    .spawn(Node { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, ..default() })
                    .with_children(|row| {
                        row.spawn(text(label, 3.1, DIM));
                        row.spawn(text(value, 3.6, INK));
                    });
            }
        });
        if !won {
            root.spawn(Node { column_gap: vh(3), align_items: AlignItems::Center, ..default() }).with_children(|line| {
                line.spawn((ImageNode::new(gfx.general[0].clone()), Node { width: vh(14), height: vh(14), ..default() }));
                line.spawn(text(encouragement(n, report.boss_hp), 3.8, GOLD));
            });
        }
        for retry in [!won, won] {
            root.spawn((text("", 4., INK), Action(retry)));
        }
    });
}

fn input(
    clock: Res<Time>,
    mut time: ResMut<ScreenTime>,
    mut session: ResMut<Session>,
    devices: Res<DeviceIntents>,
    platform: Res<crate::Platform>,
    net: Res<crate::net::Net>,
    rec: Res<Record>,
    settings: Res<crate::settings::Settings>,
    mut next: ResMut<NextState<Screen>>,
    mut actions: Query<(&Action, &mut Text, &mut TextColor)>,
    mut sfx: MessageWriter<Sfx>,
) {
    let confirm = advance_pressed(&mut time, clock.delta_secs(), &session, &devices);
    let inputs = [0, 1].map(|p| session.menu_intent(p, &devices));
    if inputs.iter().any(|i| i.nav.is_some()) {
        session.retry_city = !session.retry_city;
        sfx.write(Sfx::MenuMove);
    }
    let back = time.0 > 1. && inputs.iter().any(|i| i.back);
    if back {
        session.retry_city = false;
    }
    for (action, mut label, mut color) in &mut actions {
        let selected = action.0 == session.retry_city;
        let name = if action.0 { t("TRY AGAIN") } else { t("DISTRICT MAP") };
        set_text(&mut label, menu_label(selected, name));
        color.0 = if selected { GOLD } else { INK };
    }
    if confirm || back {
        sfx.write(Sfx::MenuPick);
        next.set(super::unlocks::after_play(&rec, &platform, &session, net.linked(), !settings.ranked(session.players())));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn loss_cannot_post_and_replay_survives_the_unlock_screen() {
        use crate::game::StageLog;
        let mut session = Session { mode: Mode::City, retry_city: true, stage: 4, ..default() };
        session.log.push(StageLog { stage: 4, tenths: 1234, won: false, kills: vec![[0; 4]], pickups: vec![0], big: vec![[0; 3]] });
        let platform = crate::Platform { achieve: Some(|_, _| {}), ..default() };
        let mut record = Record::default();
        record.unlock("first_blood");
        assert!(!super::super::board::can_submit(&session));
        assert_eq!(super::super::unlocks::after_play(&record, &platform, &session, false, false), Screen::Unlocks);
        assert_eq!(super::super::board::after_run(&session, &platform, false), Screen::Stage);
        session.log[0].won = true;
        assert!(super::super::board::can_submit(&session));
        assert_eq!(super::super::board::onward(&session), Screen::Stage);
        session.retry_city = false;
        assert_eq!(super::super::unlocks::after_play(&record, &platform, &session, true, false), Screen::CityMap);
    }

    #[test]
    fn district_nine_and_comparison() {
        assert_eq!(encouragement(9, Some(6)), "SO CLOSE, COMMANDER!");
        assert_eq!(encouragement(7, None), "YOUR ORDERS, COMMANDER?");
        assert_eq!(comparison(1199, 1200), "BEST 2:00.0   -0:00.1");
        assert_eq!(comparison(1250, 1200), "BEST 2:00.0   +0:05.0");
    }
}
