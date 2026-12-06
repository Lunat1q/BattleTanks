//! BOOT CAMP's panels in place of the HUD (`game::drill`): the general's portrait and his words typed out on the
//! left (red and shaking when angry), the drill step, the objective and his temper on the right; the flags on the
//! field.

use super::*;
use crate::game::drill::{Drill, Goal, Mark, Mood, STEPS};
use crate::game::{Mode, Screen, Session};
use crate::gfx::{Gfx, VIEW_HEIGHT, z};

#[derive(Component)]
struct Portrait;
#[derive(Component)]
struct Speech;
#[derive(Component)]
struct StepLine;
#[derive(Component)]
struct Task;
#[derive(Component)]
struct Hint;
#[derive(Component)]
struct Temper;

/// The line being typed out and how long it has been typing.
#[derive(Resource, Default)]
struct Typing {
    line: &'static str,
    t: f32,
}

/// Letters per second the general's words type out at.
const TYPE_RATE: f32 = 45.0;
/// Times he can get angry before the temper bar is full.
const TEMPER_MAX: u32 = 10;
const FIELD_VH: f32 = crate::geom::FIELD / VIEW_HEIGHT * 100.0;

pub fn plugin(app: &mut App) {
    app.init_resource::<Typing>()
        .add_systems(OnEnter(Screen::Stage), spawn)
        .add_systems(Update, (refresh, flags).run_if(in_state(Screen::Stage)).run_if(resource_exists::<Drill>));
}

/// How much of `line` shows after `t` seconds of typing.
fn typed(line: &str, t: f32) -> &str {
    let n = (t * TYPE_RATE) as usize;
    line.char_indices().nth(n).map_or(line, |(i, _)| &line[..i])
}

fn spawn(mut commands: Commands, session: Res<Session>, gfx: Res<Gfx>, mut heads: Headings, mut typing: ResMut<Typing>) {
    if session.mode != Mode::Drill {
        return;
    }
    *typing = Typing::default();
    let panel = || Node {
        flex_grow: 1.0,
        flex_basis: px(0),
        height: percent(100),
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        row_gap: vh(1.6),
        padding: UiRect::axes(vh(2.5), vh(5)),
        ..default()
    };
    commands.spawn((Node { width: percent(100), height: percent(100), ..default() }, DespawnOnExit(Screen::Stage))).with_children(|root| {
        root.spawn(panel()).with_children(|left| {
            left.spawn((ImageNode::new(gfx.general[0].clone()), Node { width: vh(26), height: vh(26), ..default() }, Portrait));
            left.spawn(text("GENERAL BOOMSWORTH", 2.8, GOLD));
            left.spawn((
                Node {
                    width: percent(100),
                    min_height: vh(22),
                    padding: UiRect::all(vh(1.6)),
                    border: UiRect::all(vh(0.5)),
                    border_radius: BorderRadius::all(vh(1.2)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.03, 0.03, 0.05, 0.92)),
                BorderColor::all(Color::srgb(0.66, 0.70, 0.78)),
            ))
            .with_child((text("", 2.7, INK), Speech));
        });
        root.spawn(Node { width: vh(FIELD_VH + 2.0), height: percent(100), ..default() });
        root.spawn(panel()).with_children(|right| {
            right.spawn(heads.node("BOOT CAMP", Block::Brick, 4.2));
            right.spawn((text("", 2.6, DIM), StepLine));
            right.spawn(Node { height: vh(2), ..default() });
            right.spawn(text("OBJECTIVE", 2.4, DIM));
            right.spawn((text("", 3.2, GOLD), Task, TextLayout::justify(Justify::Center)));
            right.spawn((text("", 2.6, INK), Hint));
            right.spawn(Node { height: vh(4), ..default() });
            right.spawn(text("GENERAL'S TEMPER", 2.4, DIM));
            right.spawn((Node { width: vh(26), height: vh(1.6), ..default() }, BackgroundColor(DIM.with_alpha(0.3)))).with_child((
                Node { width: percent(0), height: percent(100), ..default() },
                BackgroundColor(RED),
                Temper,
            ));
        });
    });
}

fn refresh(
    time: Res<Time<Real>>,
    drill: Res<Drill>,
    gfx: Res<Gfx>,
    mut typing: ResMut<Typing>,
    mut portrait: Query<(&mut ImageNode, &mut UiTransform), With<Portrait>>,
    mut texts: Query<(&mut Text, &mut TextColor, Has<Speech>, Has<StepLine>, Has<Task>, Has<Hint>)>,
    mut temper: Query<&mut Node, With<Temper>>,
) {
    let (line, mood) = drill.line();
    if typing.line != line {
        *typing = Typing { line, t: 0.0 };
    }
    typing.t += time.delta_secs();
    let t = time.elapsed_secs();
    if let Ok((mut img, mut tf)) = portrait.single_mut() {
        let face = gfx.general[mood as usize].clone();
        if img.image != face {
            img.image = face;
        }
        // Shaking with rage; otherwise a little bob while he talks.
        let talking = typed(line, typing.t).len() < line.len();
        let (dx, dy) = match mood {
            Mood::Angry => ((t * 70.0).sin() * 0.6, (t * 53.0).cos() * 0.4),
            _ if talking => (0.0, (t * 18.0).sin().abs() * -0.5),
            _ => (0.0, 0.0),
        };
        tf.translation = Val2::new(vh(dx), vh(dy));
    }
    let step = &STEPS[drill.step];
    for (mut s, mut color, speech, step_line, task, hint) in &mut texts {
        if speech {
            set_text(&mut s, typed(line, typing.t).to_string());
            color.0 = if mood == Mood::Angry { RED } else { INK };
        } else if step_line {
            set_text(&mut s, format!("DRILL {} / {}", drill.step + 1, STEPS.len()));
        } else if task {
            set_text(&mut s, step.task.to_string());
        } else if hint {
            let blink = (t * 2.5).fract() < 0.6;
            let show = step.goal == Goal::Talk && typed(line, typing.t).len() == line.len() && blink;
            set_text(&mut s, if show { "A: CONTINUE".into() } else { String::new() });
        }
    }
    if let Ok(mut n) = temper.single_mut() {
        n.width = percent(drill.anger.min(TEMPER_MAX) as f32 / TEMPER_MAX as f32 * 100.0);
    }
}

/// The flag to drive onto: drawn where the step put it, bobbing so it's hard to miss.
fn flags(
    mut commands: Commands,
    gfx: Res<Gfx>,
    time: Res<Time>,
    added: Query<Entity, Added<Mark>>,
    mut all: Query<&mut Transform, With<Mark>>,
) {
    for e in &added {
        commands.entity(e).insert(Sprite { image: gfx.flag.clone(), custom_size: Some(Vec2::splat(16.0)), ..default() });
    }
    let s = 1.0 + 0.12 * (time.elapsed_secs() * 6.0).sin();
    for mut tf in &mut all {
        tf.translation.z = z::POWERUP;
        tf.scale = Vec3::splat(s);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_type_out_letter_by_letter() {
        assert_eq!(typed("HELLO", 0.0), "");
        assert_eq!(typed("HELLO", 2.0 / TYPE_RATE + 0.001), "HE");
        assert_eq!(typed("HELLO", 10.0), "HELLO");
    }
}
