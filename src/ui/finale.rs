//! The final gate opens at the start of the victory delay. The report keeps the last frame.
use super::*;
use crate::game::{Phase, StageRun};
use crate::gfx::{GATE_HALF_PX, Gfx};
use crate::rules::FINALE_DELAY;

#[derive(Component)]
pub(super) struct Panorama;

#[derive(Component)]
pub(super) enum Part {
    Dawn,
    Gate(f32),
    Spark(f32),
    District(usize),
}

pub(super) fn scene(parent: &mut ChildSpawnerCommands, gfx: &Gfx, animated: bool) {
    let column = Node {
        display: if animated { Display::None } else { Display::Flex },
        margin: UiRect::top(vh(if animated { 1.6 } else { 0.4 })),
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::Center,
        row_gap: vh(0.8),
        ..default()
    };
    parent.spawn((column, Panorama)).with_children(|p| {
        let strip = Node { width: vh(100), height: vh(17.5), overflow: Overflow::clip(), ..default() };
        p.spawn((strip, ImageNode::new(gfx.skyline.clone()), Part::Dawn)).with_children(|sky| {
            if !animated {
                return;
            }
            // Crop before sliding so the opposite half never scrolls back into view.
            for side in [-1., 1.] {
                let half = Node {
                    position_type: PositionType::Absolute,
                    left: vh(if side < 0. { 32.5 } else { 50. }),
                    width: vh(17.5),
                    height: vh(17.5),
                    ..default()
                };
                let x = if side < 0. { 0. } else { GATE_HALF_PX };
                let rect = Rect::new(x, 0., x + GATE_HALF_PX, GATE_HALF_PX);
                sky.spawn((half, ImageNode { rect: Some(rect), ..ImageNode::new(gfx.portcullis.clone()) }, Part::Gate(side)));
            }
            for i in 0..12 {
                let star =
                    Node { position_type: PositionType::Absolute, left: vh(48.5), top: vh(7.25), width: vh(3), height: vh(3), ..default() };
                sky.spawn((star, ImageNode::new(gfx.sparkle.clone()), Part::Spark(i as f32)));
            }
        });
        let row = Node { width: vh(100), justify_content: JustifyContent::SpaceBetween, ..default() };
        p.spawn(row).with_children(|route| {
            for (index, icon) in gfx.emblems.iter().enumerate() {
                route.spawn((Node { width: vh(7), height: vh(7), ..default() }, ImageNode::new(icon.clone()), Part::District(index)));
            }
        });
        if animated {
            let salute = Node { column_gap: vh(2), align_items: AlignItems::Center, ..default() };
            p.spawn(salute).with_children(|line| {
                line.spawn((ImageNode::new(gfx.general[2].clone()), Node { width: vh(11), height: vh(11), ..default() }));
                line.spawn(text(t("WELL FOUGHT, GENERAL!"), 4., GOLD));
            });
        }
    });
}

fn progress(elapsed: f32, start: f32, duration: f32) -> f32 {
    ((elapsed - start) / duration).clamp(0., 1.)
}

pub(super) fn animate(
    run: Res<StageRun>,
    mut panorama: Query<&mut Node, With<Panorama>>,
    mut parts: Query<(&Part, &mut ImageNode, &mut UiTransform)>,
) {
    let Ok(mut panel) = panorama.single_mut() else { return };
    if run.phase != Phase::Won {
        if panel.display != Display::None {
            panel.display = Display::None;
        }
        return;
    }
    panel.display = Display::Flex;
    let t = FINALE_DELAY - run.timer;
    let open = progress(t, 0.35, 1.1);
    for (part, mut image, mut transform) in &mut parts {
        match *part {
            Part::Dawn => image.color = Color::srgb(0.16, 0.18, 0.3).mix(&Color::WHITE, open),
            Part::Gate(side) => {
                transform.translation = Val2::new(vh(side * 51. * open * open), Val::ZERO);
            }
            Part::Spark(i) => {
                let age = progress(t, 0.35, 0.7);
                let angle = i * std::f32::consts::TAU / 12.;
                let radius = age * (12. + i % 3. * 5.);
                transform.translation = Val2::new(vh(radius * angle.cos()), vh(radius * angle.sin() + age * age * 7.));
                image.color = GOLD.with_alpha(if age > 0. { 1. - age } else { 0. });
            }
            Part::District(i) => {
                let light = progress(t, 0.45 + i as f32 * 0.18, 0.25);
                image.color = Color::srgb(0.23, 0.24, 0.3).mix(&Color::WHITE, light);
                transform.scale = Vec2::splat(1. + light * (1. - light));
            }
        }
    }
}
