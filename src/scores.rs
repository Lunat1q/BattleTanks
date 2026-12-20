//! Scores: the local best (`scores.txt` next to the settings: hi score, last initials, City Run best times) and the world board on the
//! owner's score server (ADR 0009; game id `battletanks`). A classic run is sent at game over as its stage log; the
//! server recomputes and checks the score. A City Run district clear is sent as its play time and kills (boards per
//! district, fastest first); the server checks both against the district (`CITY_FACTS`).
//! The game key is baked in at build time (`BT_SCORES_KEY`, from the gitignored `scores.key`); builds without it
//! stay offline.

use crate::game::{Mode, Phase, Screen, Session, StageLog, StageRun};
use crate::rules::CITY_DISTRICTS;
use bevy::prelude::*;
use std::sync::{Arc, Mutex};

pub const URL: &str = "https://scores.maxpodolski.com/api/games/battletanks/scores?format=text";
const KEY: Option<&str> = option_env!("BT_SCORES_KEY");
const FILE: &str = "scores.txt";

/// Local best and the initials last entered per slot.
#[derive(Resource, Clone, PartialEq, Debug, Default)]
pub struct Best {
    pub hi: u32,
    pub names: [String; 2],
    /// Fastest City Run clear per player count (1P, 2P) and district, tenths of a second; 0 = none yet.
    pub(crate) city: [[[u32; CITY_DISTRICTS]; 2]; 2],
    /// Pre-split times have no difficulty metadata.
    pub(crate) legacy: [[u32; CITY_DISTRICTS]; 2],
}

impl Best {
    pub fn parse(text: &str) -> Self {
        let get = |k: &str| text.lines().find_map(|l| l.trim().strip_prefix(k).map(str::to_string));
        let name = |k: &str, d: &str| get(k).map(|n| clean_name(&n)).filter(|n| !n.is_empty()).unwrap_or(d.into());
        let times = |k: &str| {
            let mut t = [0; CITY_DISTRICTS];
            for (slot, v) in t.iter_mut().zip(get(k).unwrap_or_default().split(',')) {
                *slot = v.trim().parse().unwrap_or(0);
            }
            t
        };
        Best {
            hi: get("hi=").and_then(|v| v.parse().ok()).unwrap_or(0),
            names: [name("name1=", "AAA"), name("name2=", "BBB")],
            legacy: [times("city1="), times("city2=")],
            city: [[times("normal1="), times("normal2=")], [times("easy1="), times("easy2=")]],
        }
    }
    pub fn serialize(&self) -> String {
        let times = |t: &[u32]| t.iter().map(u32::to_string).collect::<Vec<_>>().join(",");
        let [one, two] = &self.legacy;
        let mut out =
            format!("hi={}\nname1={}\nname2={}\ncity1={}\ncity2={}\n", self.hi, self.names[0], self.names[1], times(one), times(two));
        for (key, [a, b]) in ["normal", "easy"].into_iter().zip(&self.city) {
            out.push_str(&format!("{key}1={}\n{key}2={}\n", times(a), times(b)));
        }
        out
    }

    fn city_slot(&mut self, easy: bool, players: usize, district: usize) -> Option<&mut u32> {
        self.city[easy as usize].get_mut(players.clamp(1, 2) - 1)?.get_mut(district.checked_sub(1)?)
    }

    /// The fastest clear of `district` (1-based) with `players`, if any.
    pub fn city_time(&self, easy: bool, players: usize, district: usize) -> Option<u32> {
        let t = *self.city[easy as usize].get(players.clamp(1, 2) - 1)?.get(district.checked_sub(1)?)?;
        (t > 0).then_some(t)
    }

    /// A clear in `tenths`: kept if it is the first or the fastest. True if it is a new best.
    pub fn clear_city(&mut self, easy: bool, players: usize, district: usize, tenths: u32) -> bool {
        let Some(t) = self.city_slot(easy, players, district) else { return false };
        let new = tenths > 0 && (*t == 0 || tenths < *t);
        if new {
            *t = tenths;
        }
        new
    }
}

/// Longest name the entry takes.
pub const NAME_LEN: usize = 7;

/// Up to `NAME_LEN` letters A-Z, upper case; everything else dropped (the server checks the same).
pub fn clean_name(s: &str) -> String {
    s.chars().filter(char::is_ascii_alphabetic).map(|c| c.to_ascii_uppercase()).take(NAME_LEN).collect()
}

/// One board line.
#[derive(Clone, PartialEq, Debug)]
pub struct Row {
    pub rank: u32,
    pub score: u32,
    pub stages: u32,
    pub names: String,
}

/// The server's answer: our rank (`None` = beyond the kept top 100), runs ever sent to this board, and the
/// top rows plus the ones around ours.
#[derive(Clone, PartialEq, Debug)]
pub struct Board {
    pub rank: Option<u32>,
    pub total: u32,
    pub rows: Vec<Row>,
}

/// Plain-text answer (no JSON parser in the game): `you <rank|0> <total>`, then `rank<TAB>score<TAB>progress<TAB>names`
/// (progress = stages cleared).
pub fn parse_board(text: &str) -> Option<Board> {
    let mut lines = text.lines();
    let head: Vec<u32> = lines.next()?.strip_prefix("you ")?.split(' ').map(|v| v.parse().ok()).collect::<Option<_>>()?;
    let [rank, total] = head[..] else { return None };
    let rows = lines
        .filter_map(|l| {
            let f: Vec<&str> = l.splitn(4, '\t').collect();
            let [r, s, st, n] = f[..] else { return None };
            Some(Row { rank: r.parse().ok()?, score: s.parse().ok()?, stages: st.parse().ok()?, names: n.to_string() })
        })
        .collect();
    Some(Board { rank: (rank > 0).then_some(rank), total, rows })
}

/// JSON body for a run. Names are already `clean_name`d, so no escaping is needed.
pub fn payload(names: &[String], score: u32, log: &[StageLog]) -> String {
    let list = |v: &[u32]| v.iter().map(u32::to_string).collect::<Vec<_>>().join(",");
    let stages: Vec<String> = log
        .iter()
        .map(|s| {
            let kills: Vec<String> = s.kills.iter().map(|k| format!("[{}]", list(k))).collect();
            format!(
                r#"{{"stage":{},"tenths":{},"won":{},"kills":[{}],"pickups":[{}]}}"#,
                s.stage,
                s.tenths,
                s.won,
                kills.join(","),
                list(&s.pickups)
            )
        })
        .collect();
    let names: Vec<String> = names.iter().map(|n| format!("\"{n}\"")).collect();
    format!(
        r#"{{"version":"{}","players":{},"names":[{}],"score":{score},"stages":[{}]}}"#,
        env!("CARGO_PKG_VERSION"),
        names.len(),
        names.join(","),
        stages.join(",")
    )
}

/// JSON body for a City Run district clear: the play time is the score, the kills prove the clear was played.
pub fn city_payload(names: &[String], log: &StageLog) -> String {
    let list = |v: &[u32]| v.iter().map(u32::to_string).collect::<Vec<_>>().join(",");
    let rows = |v: Vec<String>| v.iter().map(|r| format!("[{r}]")).collect::<Vec<_>>().join(",");
    let names: Vec<String> = names.iter().map(|n| format!("\"{n}\"")).collect();
    format!(
        r#"{{"version":"{}","mode":"city","district":{},"players":{},"names":[{}],"tenths":{},"kills":[{}],"big":[{}]}}"#,
        env!("CARGO_PKG_VERSION"),
        log.stage,
        names.len(),
        names.join(","),
        log.tenths,
        rows(log.kills.iter().map(|k| list(k)).collect()),
        rows(log.big.iter().map(|k| list(k)).collect())
    )
}

/// `m:ss.t` for a City Run time in tenths.
pub fn clock_text(tenths: u32) -> String {
    format!("{}:{:02}.{}", tenths / 600, tenths / 10 % 60, tenths % 10)
}

/// Default `Post`: the `curl` that ships with Windows 10+ (and every desktop Linux/macOS), so the game needs no
/// HTTP/TLS crates. ponytail: a missing curl just means offline; swap in a client crate if that ever bites.
pub fn curl_post(url: &str, key: &str, body: &str) -> Result<String, String> {
    let header = format!("X-Game-Key: {key}");
    curl(&["-H", "Content-Type: application/json", "-H", &header, "--data-binary", "@-", url], Some(body))
}

/// Default `fetch_board`: a plain GET through the same `curl`.
pub fn curl_get(url: &str) -> Result<String, String> {
    curl(&[url], None)
}

fn curl(args: &[&str], body: Option<&str>) -> Result<String, String> {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let mut cmd = Command::new("curl");
    cmd.args(["-sS", "--fail-with-body", "--max-time", "15"])
        .args(args)
        .stdin(if body.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut cmd, 0x0800_0000); // CREATE_NO_WINDOW
    let mut child = cmd.spawn().map_err(|e| format!("curl: {e}"))?;
    if let Some(body) = body {
        child.stdin.take().ok_or("curl stdin")?.write_all(body.as_bytes()).map_err(|e| e.to_string())?;
    }
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if out.status.success() {
        Ok(text)
    } else {
        Err(if text.is_empty() { String::from_utf8_lossy(&out.stderr).trim().into() } else { text })
    }
}

/// The online board: idle, waiting for the worker, or its answer.
#[derive(Resource, Default)]
pub struct Online {
    pub pending: Option<Arc<Mutex<Option<Result<String, String>>>>>,
    pub result: Option<Result<Board, String>>,
}

impl Online {
    /// Sending works in this build and on this host.
    pub fn available(platform: &crate::Platform) -> bool {
        KEY.is_some() && platform.post_score.is_some()
    }

    pub fn send(&mut self, platform: &crate::Platform, body: String) {
        let (Some(key), Some(post)) = (KEY, platform.post_score) else { return };
        let slot = Arc::new(Mutex::new(None));
        let out = slot.clone();
        std::thread::spawn(move || {
            let r = post(URL, key, &body);
            if let Ok(mut o) = out.lock() {
                *o = Some(r);
            }
        });
        self.pending = Some(slot);
        self.result = None;
    }

    pub fn sending(&self) -> bool {
        self.pending.is_some()
    }
}

fn poll(mut online: ResMut<Online>) {
    let Some(r) = online.pending.as_ref().and_then(|p| p.lock().ok()?.take()) else { return };
    online.pending = None;
    online.result = Some(r.and_then(|t| parse_board(&t).ok_or_else(|| format!("bad answer: {t}"))));
    if let Some(Err(e)) = &online.result {
        warn!("score not sent: {e}");
    }
}

/// Leaving a stage or district (won, lost or quit) records it for the online score. After the end delay, so kills
/// in the last 3 s count too (the clock stopped at the last kill).
fn log_stage(mut session: ResMut<Session>, run: Res<StageRun>) {
    if session.mode == Mode::Versus || session.practice {
        return; // no world board, no run to log
    }
    let entry = StageLog {
        stage: session.stage,
        tenths: (run.clock * 10.0) as u32,
        won: run.phase == Phase::Won,
        kills: session.slots.iter().flatten().map(|s| s.kills).collect(),
        pickups: session.slots.iter().flatten().map(|s| s.pickups).collect(),
        big: session.slots.iter().flatten().map(|s| s.big).collect(),
    };
    session.log.push(entry);
}

pub fn save(best: &Best) {
    let Some(p) = crate::settings::data_file(FILE) else { return };
    if let Err(e) = p.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| std::fs::write(&p, best.serialize())) {
        warn!("could not save scores to {}: {e}", p.display());
    }
}

/// A screen change after play: keep a new local best (and a district's fastest clear on its results).
pub(crate) fn keep_best(
    settings: Res<crate::settings::Settings>,
    state: Res<State<Screen>>,
    session: Res<Session>,
    mut best: ResMut<Best>,
) {
    let mut news = false;
    if session.hi_score > best.hi {
        best.hi = session.hi_score;
        news = true;
    }
    if let Some(l) = session.log.last().filter(|l| *state.get() == Screen::Results && session.mode == Mode::City && l.won) {
        news |= best.clear_city(settings.easy_mode, l.kills.len(), l.stage, l.tenths);
    }
    if news {
        save(&best);
    }
}

pub fn plugin(app: &mut App) {
    let best = crate::settings::data_file(FILE).and_then(|p| std::fs::read_to_string(p).ok()).map_or(Best::parse(""), |t| Best::parse(&t));
    app.world_mut().resource_mut::<Session>().hi_score = best.hi;
    app.insert_resource(best)
        .init_resource::<Online>()
        .add_systems(OnEnter(Screen::Results), keep_best)
        .add_systems(OnEnter(Screen::GameOver), keep_best)
        .add_systems(OnEnter(Screen::Title), keep_best)
        .add_systems(OnExit(Screen::Stage), log_stage)
        .add_systems(Update, poll);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn best_file_round_trips_and_cleans_names() {
        let b = Best::parse("hi=12300\nname1=ab1c\nname2=\n");
        assert_eq!(b, Best { hi: 12300, names: ["ABC".into(), "BBB".into()], ..Best::default() });
        assert_eq!(Best::parse(&b.serialize()), b);
        assert_eq!(Best::parse("garbage").hi, 0);
    }

    #[test]
    fn city_best_times_keep_the_fastest_per_player_count() {
        let mut b = Best::parse("");
        assert_eq!(b.city_time(false, 1, 3), None);
        assert!(b.clear_city(false, 1, 3, 1500));
        assert!(!b.clear_city(false, 1, 3, 1600), "slower: kept the old one");
        assert!(b.clear_city(false, 1, 3, 1400));
        assert!(b.clear_city(false, 2, 3, 2000), "2P has its own");
        assert!(!b.clear_city(false, 1, 0, 100) && !b.clear_city(false, 1, CITY_DISTRICTS + 1, 100), "no such district");
        assert_eq!((b.city_time(false, 1, 3), b.city_time(false, 2, 3), b.city_time(false, 1, 4)), (Some(1400), Some(2000), None));
        assert_eq!(Best::parse(&b.serialize()), b);
        assert!(b.clear_city(true, 1, 3, 1200));
        assert_eq!(b.city_time(false, 1, 3), Some(1400));
        assert_eq!(Best::parse(&b.serialize()), b);
        let old = Best::parse("city1=5,x\n");
        assert_eq!(old.city_time(false, 1, 1), None);
        assert_eq!(Best::parse(&old.serialize()).legacy[0][0], 5);
    }

    #[test]
    fn board_answer_parses() {
        let b = parse_board("you 2 340\n1\t9000\t5\tMAX & ZED\n2\t8000\t4\tAAA\n").unwrap();
        assert_eq!((b.rank, b.total, b.rows.len()), (Some(2), 340, 2));
        assert_eq!(b.rows[0], Row { rank: 1, score: 9000, stages: 5, names: "MAX & ZED".into() });
        assert_eq!(parse_board("you 0 5\n").unwrap().rank, None);
        assert!(parse_board("<html>").is_none());
    }

    #[test]
    fn payload_is_the_stage_log() {
        let log =
            [StageLog { stage: 3, tenths: 905, won: true, kills: vec![[1, 2, 0, 0], [0, 0, 1, 4]], pickups: vec![1, 0], big: vec![] }];
        let body = payload(&["MAX".into(), "ZED".into()], 4200, &log);
        assert!(body.contains(r#""players":2,"names":["MAX","ZED"],"score":4200"#), "{body}");
        assert!(
            body.ends_with(r#""stages":[{"stage":3,"tenths":905,"won":true,"kills":[[1,2,0,0],[0,0,1,4]],"pickups":[1,0]}]}"#),
            "{body}"
        );
    }

    #[test]
    fn city_payload_is_time_and_kills() {
        let log = StageLog { stage: 4, tenths: 1503, won: true, kills: vec![[3, 1, 0, 0]], pickups: vec![2], big: vec![[20, 3, 1]] };
        let body = city_payload(&["MAX".into()], &log);
        assert!(body.starts_with(r#"{"version":""#), "{body}");
        assert!(
            body.ends_with(r#""mode":"city","district":4,"players":1,"names":["MAX"],"tenths":1503,"kills":[[3,1,0,0]],"big":[[20,3,1]]}"#),
            "{body}"
        );
        assert_eq!(clock_text(1503), "2:30.3");
        assert_eq!(clock_text(7), "0:00.7");
    }

    /// Per district: climb time (tenths), placed enemies, turrets, mini-bosses. The score server's
    /// `CityRules.Facts` (score_server repo) has the same table; change both when a district map changes.
    const CITY_FACTS: [[u32; 4]; crate::rules::CITY_DISTRICTS] = [
        [627, 82, 6, 2],
        [665, 74, 8, 2],
        [700, 86, 8, 3],
        [752, 100, 20, 3],
        [805, 108, 20, 4],
        [848, 106, 24, 6],
        [743, 92, 24, 4],
        [777, 100, 32, 4],
        [810, 103, 30, 6],
        [843, 93, 36, 6],
    ];

    #[test]
    fn city_facts_match_the_maps_and_the_server() {
        use crate::geom::FIELD;
        use crate::rules::{PLAYER_SPEED, Rank};
        for (i, facts) in CITY_FACTS.iter().enumerate() {
            let d = crate::city_map::load(i + 1);
            let count = |r| d.spawns.iter().filter(|s| s.rank == r).count() as u32;
            let boss_top = d.spawns.iter().find(|s| s.rank == Rank::Boss).map(|s| s.pos.y + 16.0).unwrap();
            // The boss wakes once fully in view, and the view keeps the lead tank at 55 % height: the lead must
            // drive at least this far from the start row at full speed.
            let climb = ((boss_top - 0.45 * FIELD - crate::game::stage::PLAYER_SPAWNS[0].y) / PLAYER_SPEED * 10.0) as u32;
            let got = [climb, count(Rank::Normal), count(Rank::Turret), count(Rank::Mini)];
            assert_eq!(&got, facts, "district {}: update CITY_FACTS and score_server CityRules.Facts", i + 1);
            // The server wants every turret and mini-boss dead: each turret guards a gate the boss sits behind, and a
            // live mini-boss holds the camera well below the boss.
            assert!(d.spawns.iter().all(|s| s.rank != Rank::Turret || s.bastion.is_some()), "district {}", i + 1);
            assert!(d.spawns.iter().all(|s| s.rank != Rank::Mini || s.pos.y + 12.0 < boss_top - FIELD), "district {}", i + 1);
        }
    }
}
