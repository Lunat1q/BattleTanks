//! The 58 achievements (`.claude/docs/achievements.md`). `key` is permanent: it names the host's id and the line in
//! `achievements.txt`, and Play Games can't delete a published one.

use crate::lang::en;

/// `name` and `desc` are English table keys: shown through `lang::t`, sent as they are to the store sheet.
pub struct Ach {
    pub key: &'static str,
    pub group: &'static str,
    pub name: &'static str,
    pub desc: &'static str,
    pub hidden: bool,
    /// Counter target; 0 = unlocks once.
    pub steps: u32,
    /// Play Games points (multiples of 5, 970 in all).
    pub pts: u32,
}

const fn a(group: &'static str, key: &'static str, name: &'static str, desc: &'static str, hidden: bool, steps: u32, pts: u32) -> Ach {
    Ach { key, group, name, desc, hidden, steps, pts }
}

const C: &str = "Classic";
const D: &str = "Solo and duo";
const R: &str = "City Run";
const M: &str = "City Run: more";
const K: &str = "Kills, streaks, score, power-ups";
const F: &str = "Just for fun";

pub const LIST: [Ach; 58] = [
    // BOOT CAMP is a practice run the tracker skips: `drill::run` unlocks these at its last A (`drill::medals`).
    a(C, "boot_camp", en("Basic Training"), en("Graduate from General Boomsworth's BOOT CAMP."), false, 0, 5),
    a(
        C,
        "boot_camp_flawless",
        en("Teacher's Pet"),
        en("Finish BOOT CAMP flawlessly: no tank lost, no friendly fire, HQ standing."),
        false,
        0,
        15,
    ),
    a(C, "first_blood", en("First Blood"), en("Destroy your first enemy tank."), false, 0, 5),
    a(C, "stage_1", en("Rookie"), en("Clear stage 1."), false, 0, 5),
    a(C, "stage_10", en("Veteran"), en("Clear stage 10."), false, 0, 10),
    a(C, "stage_20", en("Commander"), en("Clear stage 20."), false, 0, 20),
    a(C, "stage_30", en("Last Stand"), en("Clear stage 30."), false, 0, 40),
    a(C, "second_lap", en("Second Lap"), en("Clear stage 31: the maps start over, the enemies don't."), true, 0, 50),
    a(C, "flawless", en("Flawless"), en("Clear a classic stage without losing a tank."), false, 0, 10),
    a(C, "iron_wall", en("Iron Wall"), en("Clear 5 classic stages in a row without losing a tank, in one run."), false, 0, 30),
    a(D, "lone_wolf", en("Lone Wolf"), en("Clear stage 20 in a one-player run."), false, 0, 30),
    a(D, "duo_stage", en("Brothers in Arms"), en("Clear a classic stage with two players."), false, 0, 10),
    a(D, "duo_city", en("City Duo"), en("Clear a City Run district with two players."), false, 0, 15),
    a(D, "lan_party", en("LAN Party"), en("Clear a stage or district in LAN co-op."), false, 0, 15),
    a(D, "lifeline", en("Lifeline"), en("Borrow a spare tank from your partner."), false, 0, 5),
    a(R, "city_1", en("Off the Beaten Track"), en("Flattened the farms, the hedges and one very confused scarecrow."), false, 0, 5),
    a(R, "city_2", en("Everything Must Go"), en("Clearance sale: the stalls, the arcades and the stallholders' tanks."), false, 0, 10),
    a(R, "city_3", en("Lock, Stock and Barrel"), en("Took the locks, the bridges and the boss's last barrel."), false, 0, 10),
    a(R, "city_4", en("Urban Renewal"), en("The church has a new skylight. You're welcome."), false, 0, 15),
    a(R, "city_5", en("Strike While the Iron's Hot"), en("Cooled the ironworks down. Permanently."), false, 0, 15),
    a(R, "city_6", en("Cool Under Fire"), en("Kept your head on the ice. Most of the other tanks didn't."), false, 0, 20),
    a(R, "city_7", en("Dock Holiday"), en("Every container opened, every crane bent. Shipping is delayed."), false, 0, 20),
    a(R, "city_8", en("Off the Rails"), en("The 5:15 to the Citadel is cancelled due to tanks on the line."), false, 0, 25),
    a(R, "city_9", en("Gatecrasher"), en("Didn't knock."), false, 0, 30),
    a(R, "city_10", en("Siege the Day"), en("The Citadel has fallen. Somebody tell the boss, he's still on fire."), false, 0, 40),
    a(M, "untouchable", en("Untouchable"), en("Clear a district without losing a tank."), false, 0, 20),
    a(M, "ghost", en("Ghost"), en("Clear The Citadel without losing a tank."), true, 0, 50),
    a(M, "digger", en("Digger"), en("Open a secret stash."), false, 0, 5),
    a(M, "treasure_hunter", en("Treasure Hunter"), en("Open all 3 secret stashes in one district."), false, 0, 15),
    a(M, "boss_slayer", en("Boss Slayer"), en("Destroy 10 district bosses."), false, 10, 15),
    a(M, "wallbreaker", en("Wallbreaker"), en("Destroy 100 bastion turrets."), false, 100, 15),
    a(K, "kills_100", en("Tank Buster"), en("Destroy 100 enemy tanks."), false, 100, 10),
    a(K, "kills_1000", en("Scrap Dealer"), en("Destroy 1,000 enemy tanks."), false, 1000, 25),
    a(K, "kills_5000", en("Tank Graveyard"), en("Destroy 5,000 enemy tanks."), false, 5000, 50),
    a(K, "can_opener", en("Can Opener"), en("Destroy 100 HEAVY tanks."), false, 100, 20),
    a(K, "streak_10", en("Hot Streak"), en("Destroy 10 enemies in a row without losing a tank."), false, 0, 10),
    a(K, "streak_25", en("Rampage"), en("Destroy 25 enemies in a row without losing a tank."), false, 0, 20),
    a(K, "streak_50", en("Unstoppable"), en("Destroy 50 enemies in a row without losing a tank."), false, 0, 40),
    a(K, "score_20k", en("Twenty Grand"), en("Score 20,000 points in one classic run."), false, 0, 10),
    a(K, "score_50k", en("Fifty Grand"), en("Score 50,000 points in one classic run."), false, 0, 20),
    a(K, "score_100k", en("Six Figures"), en("Score 100,000 points in one classic run."), false, 0, 40),
    a(K, "clean_sweep", en("Clean Sweep"), en("Destroy 4 or more enemies with one grenade."), false, 0, 10),
    a(K, "fully_loaded", en("Fully Loaded"), en("Reach star level 3."), false, 0, 5),
    a(
        F,
        "friends_like_these",
        en("With Friends Like These"),
        en("Stun your partner with friendly fire and watch an enemy finish the job."),
        true,
        0,
        10,
    ),
    a(F, "star_thief", en("Star Thief"), en("Take every star in a City Run district while your partner gets none."), true, 0, 15),
    a(F, "own_goal", en("Own Goal"), en("Shoot your own base."), true, 0, 5),
    a(F, "borrowed_time", en("Borrowed Time"), en("Take your partner's last spare tank and lose it within 10 seconds."), true, 0, 10),
    a(F, "loan_shark", en("Loan Shark"), en("Borrow 5 tanks from your partner in one run."), false, 0, 10),
    a(
        F,
        "conscientious_objector",
        en("Conscientious Objector"),
        en("Clear a classic stage in two-player without a single kill. Your partner did all 20."),
        true,
        0,
        10,
    ),
    a(F, "backseat_driver", en("Backseat Driver"), en("Be out of tanks when your partner clears the stage alone."), true, 0, 5),
    a(F, "overkill", en("Overkill"), en("Use a grenade on an empty field."), true, 0, 5),
    a(F, "six_pack", en("Six Pack"), en("Destroy 6 enemies with one grenade."), true, 0, 15),
    a(F, "mutual_destruction", en("Mutual Destruction"), en("You and an enemy destroy each other in the same moment."), true, 0, 10),
    a(
        F,
        "hanging_by_a_thread",
        en("Hanging by a Thread"),
        en("Clear a classic stage with every brick of the base ring shot away."),
        false,
        0,
        10,
    ),
    a(F, "ff_enthusiast", en("Friendly Fire Enthusiast"), en("Stun your partner 10 times in one stage."), false, 0, 5),
    a(F, "bathroom_break", en("Bathroom Break"), en("Pause 10 times in one stage."), true, 0, 5),
    a(F, "bullet_ballet", en("Bullet Ballet"), en("Cancel 100 enemy shells with your own."), false, 100, 10),
    // The hint to the title's secret combo (`ui::title::COMBO`), so it stays visible.
    a(
        F,
        "look_both_ways",
        en("Look Both Ways"),
        en("Crossed a two-lane road the way Mum taught you, then honked. On the very first screen."),
        false,
        0,
        10,
    ),
];

/// The groups in list order with their short tab label.
pub const TABS: [(&str, &str); 6] =
    [(C, en("CLASSIC")), (D, en("DUO")), (R, en("CITY")), (M, en("CITY+")), (K, en("COMBAT")), (F, en("FUN"))];

pub fn total_pts() -> u32 {
    LIST.iter().map(|a| a.pts).sum()
}

pub fn find(key: &str) -> Option<&'static Ach> {
    LIST.iter().find(|a| a.key == key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_unique_and_fit_play_games() {
        for (i, x) in LIST.iter().enumerate() {
            assert!(LIST[..i].iter().all(|y| y.key != x.key), "{} twice", x.key);
            // Android resource names: lower case, digits, underscores.
            assert!(x.key.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_'), "{}", x.key);
            assert!(x.name.len() <= 100 && x.desc.len() <= 500, "{}", x.key);
            assert!(x.pts > 0 && x.pts % 5 == 0, "{}", x.key);
            assert!(TABS.iter().any(|t| t.0 == x.group), "{}", x.key);
        }
        assert_eq!(total_pts(), 970, "Play Games allows 1000 per game");
    }

    /// The ACHIEVEMENTS rows have room for one line of description; a 102-letter one wrapped and was cut off (0.8.2).
    #[test]
    fn descriptions_fit_one_row() {
        for x in &LIST {
            assert!(x.desc.len() <= 86, "{}: {} letters", x.key, x.desc.len());
        }
    }
}
