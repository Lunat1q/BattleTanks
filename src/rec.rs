//! Trailer recorder (dev only): `BT_REC=<dir>` runs the game on a fixed 1/60 s clock and pipes every frame into
//! `ffmpeg` (on PATH) as `<dir>/video.mp4` (1080p60, no sound), for `BT_REC_SECS` seconds (default 10), then quits.
//! Sound is rebuilt afterwards: `<dir>/sfx.txt` lists `frame name` for each effect played (deduped per frame, as
//! `audio` plays them) and `<dir>/sfx/<name>.wav` holds the effects. Use with the `BT_SHOT`-style scene switches
//! (`dev`, `game::director`); live sound stays off. Slow frames don't matter: game time only moves per frame.

use crate::game::Sfx;
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
use bevy::time::TimeUpdateStrategy;
use bevy::window::{Monitor, PrimaryMonitor, PrimaryWindow, WindowPosition};
use std::collections::BTreeMap;
use std::io::Write;
use std::sync::mpsc::{Sender, channel};
use std::time::Duration;

/// Frames still captured after the last one is asked for (a screenshot lands a frame or two later).
const TAIL: u32 = 20;

/// A captured frame: its number, size and RGBA bytes; `None` ends the video.
type Frame = Option<(u32, u32, u32, Vec<u8>)>;

#[derive(Resource)]
struct Rec {
    dir: String,
    frames: u32,
    frame: u32,
    tx: Sender<Frame>,
    writer: Option<std::thread::JoinHandle<()>>,
    log: String,
}

pub fn plugin(app: &mut App) {
    let Ok(dir) = std::env::var("BT_REC") else { return };
    let secs: f32 = std::env::var("BT_REC_SECS").ok().and_then(|v| v.parse().ok()).unwrap_or(10.0);
    std::fs::create_dir_all(format!("{dir}/sfx")).expect("BT_REC: can't make the folder");
    for (s, wav) in crate::audio::sounds() {
        _ = std::fs::write(format!("{dir}/sfx/{s:?}.wav"), wav);
    }
    let (tx, rx) = channel::<Frame>();
    let out = format!("{dir}/video.mp4");
    let writer = std::thread::spawn(move || write_video(rx, &out));
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / 60.0)))
        .insert_resource(Rec { dir, frames: (secs * 60.0) as u32, frame: 0, tx, writer: Some(writer), log: String::new() })
        .add_systems(Update, place)
        .add_systems(Last, capture.run_if(|w: Query<&Window, With<PrimaryWindow>>| w.iter().any(|w| w.visible)));
}

/// Frames arrive out of order: hold them until their turn, then feed ffmpeg's raw input.
fn write_video(rx: std::sync::mpsc::Receiver<Frame>, out: &str) {
    let mut ffmpeg: Option<std::process::Child> = None;
    let mut held = BTreeMap::new();
    let mut next = 0;
    let feed = |ffmpeg: &mut Option<std::process::Child>, w: u32, h: u32, bytes: &[u8]| {
        let child = ffmpeg.get_or_insert_with(|| {
            let size = format!("{w}x{h}");
            let args = ["-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgba", "-s", &size, "-r", "60", "-i", "-"];
            let enc = ["-c:v", "libx264", "-preset", "medium", "-crf", "14", "-pix_fmt", "yuv420p", out];
            let mut cmd = std::process::Command::new("ffmpeg");
            cmd.args(args).args(enc).stdin(std::process::Stdio::piped());
            // No console window of its own: one popping up took the focus from the owner's fullscreen game.
            #[cfg(windows)]
            std::os::windows::process::CommandExt::creation_flags(&mut cmd, 0x0800_0000); // CREATE_NO_WINDOW
            cmd.spawn().expect("BT_REC needs ffmpeg on PATH")
        });
        _ = child.stdin.as_mut().unwrap().write_all(bytes);
    };
    while let Ok(Some((n, w, h, bytes))) = rx.recv() {
        held.insert(n, (w, h, bytes));
        while let Some((w, h, bytes)) = held.remove(&next) {
            feed(&mut ffmpeg, w, h, &bytes);
            next += 1;
        }
    }
    // Whatever never came (shouldn't happen) is skipped, the rest goes in order.
    for (_, (w, h, bytes)) in held {
        feed(&mut ffmpeg, w, h, &bytes);
    }
    if let Some(mut child) = ffmpeg {
        drop(child.stdin.take());
        _ = child.wait();
    }
}

/// Shows the hidden window centred on a monitor other than the primary one (the primary if there is no other), once
/// the monitors are known. (`MonitorSelection::Index` at creation found none yet.)
fn place(mut windows: Query<&mut Window, With<PrimaryWindow>>, monitors: Query<(&Monitor, Has<PrimaryMonitor>)>) {
    let Ok(mut w) = windows.single_mut() else { return };
    if w.visible {
        return;
    }
    let Some((m, _)) = monitors.iter().min_by_key(|(_, primary)| *primary) else { return };
    let size = IVec2::new(w.physical_width() as i32, w.physical_height() as i32);
    let room = IVec2::new(m.physical_width as i32, m.physical_height as i32);
    w.position = WindowPosition::At(m.physical_position + (room - size).max(IVec2::ZERO) / 2);
    w.visible = true;
}

fn capture(mut commands: Commands, mut rec: ResMut<Rec>, mut sfx: MessageReader<Sfx>, mut exit: MessageWriter<AppExit>) {
    let n = rec.frame;
    rec.frame += 1;
    if n < rec.frames {
        let mut played: Vec<Sfx> = Vec::new();
        for &s in sfx.read() {
            if !played.contains(&s) {
                played.push(s);
                rec.log += &format!("{n} {s:?}\n");
            }
        }
        let tx = rec.tx.clone();
        commands.spawn(Screenshot::primary_window()).observe(move |shot: On<ScreenshotCaptured>| {
            let img = shot.image.clone();
            let (w, h) = (img.width(), img.height());
            if let Ok(dynamic) = img.try_into_dynamic() {
                _ = tx.send(Some((n, w, h, dynamic.to_rgba8().into_raw())));
            }
        });
    } else if n == rec.frames + TAIL {
        _ = rec.tx.send(None);
        if let Some(w) = rec.writer.take() {
            _ = w.join();
        }
        _ = std::fs::write(format!("{}/sfx.txt", rec.dir), &rec.log);
        info!("rec: {} frames in {}", rec.frames, rec.dir);
        exit.write(AppExit::Success);
    }
}
