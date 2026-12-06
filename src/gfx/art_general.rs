//! General Boomsworth, BOOT CAMP's drill instructor (`game::drill`): a 24x24 pixel portrait per mood. Peaked cap,
//! big moustache, medals; angry he goes red, shouts and steams.

use super::art_badges::image;
use crate::game::drill::Mood;
use bevy::prelude::Image;

pub const PX: usize = 24;

const FACE: [&str; PX] = [
    "........................",
    ".......KKKKKKKKKK.......",
    ".....KKGGGGGGGGGGKK.....",
    "....KGGGGGGYYGGGGGGK....",
    "...KGGGGGGYRRYGGGGGGK...",
    "...KGGGGGGGYYGGGGGGGK...",
    "...KggggggggggggggggK...",
    "..KBBBBBBBBBBBBBBBBBBK..",
    "...KSSSSSSSSSSSSSSSSK...",
    "...KSKKKKKSSSSKKKKKSK...",
    "..KsSSSEESSSSSSEESSSsK..",
    "..KsSSSSSSSSSSSSSSSSsK..",
    "...KSSSSSSSssSSSSSSSK...",
    "...KSSHHHHHssHHHHHSSK...",
    "...KSHHHHHHHHHHHHHHSK...",
    "...KSHHhSSKKKKSShHHSK...",
    "....KSSSSSSSSSSSSSSK....",
    ".....KSSSSSSSSSSSSK.....",
    "......KKSSSSSSSSKK......",
    "...KKKUUKKSSSSKKUUKKK...",
    ".KKUUYYUUUKKKKUUURRUUKK.",
    "KUUYYYYUUUUUUUURRYRRUUUK",
    "KUUUUUUUUUUUUUUURRRUUUUK",
    "KuuuuuuuuuuuuuuuuuuuuuuK",
];

/// Rows that change with the mood: brows, mouth (and steam when angry).
fn rows(mood: Mood) -> &'static [(usize, &'static str)] {
    match mood {
        Mood::Stern => &[],
        Mood::Angry => &[
            (0, "PP....................PP"),
            (1, ".PP....KKKKKKKKKK....PP."),
            (2, "PP...KKGGGGGGGGGGKK...PP"),
            (8, "...KSKKSSSSSSSSSSKKSK..."),
            (9, "...KSSSKKKSSSSKKKSSSK..."),
            (15, "...KSHHhMMMMMMMMhHHSK..."),
            (16, "....KSSKRRRRRRRRKSSK...."),
        ],
        Mood::Pleased => &[
            (8, "...KSSKKKSSSSSSKKKSSK..."),
            (9, "...KSKSSSKSSSSKSSSKSK..."),
            (15, "...KSHHhSKSSSSKShHHSK..."),
            (16, "....KSSSSSKKKKSSSSSK...."),
        ],
    }
}

/// The portrait's pixels as text rows, top first.
pub fn grid(mood: Mood) -> [&'static str; PX] {
    let mut g = FACE;
    for &(i, r) in rows(mood) {
        g[i] = r;
    }
    g
}

fn color(c: char, mood: Mood) -> [u8; 4] {
    let (skin, shade) = match mood {
        Mood::Stern => ([236, 184, 140], [196, 140, 104]),
        Mood::Angry => ([232, 96, 72], [186, 58, 48]),
        Mood::Pleased => ([242, 194, 152], [200, 148, 110]),
    };
    let [r, g, b] = match c {
        'K' => [22, 20, 26],
        'G' => [78, 98, 52],
        'g' => [52, 68, 36],
        'Y' => [250, 200, 70],
        'R' => [205, 45, 40],
        'B' => [28, 28, 34],
        'S' => skin,
        's' => shade,
        'H' => [228, 228, 234],
        'h' => [160, 160, 172],
        'E' => [16, 16, 20],
        'M' => [70, 18, 22],
        'U' => [88, 108, 62],
        'u' => [60, 76, 44],
        'P' => return [236, 236, 242, 190],
        _ => return [0; 4],
    };
    [r, g, b, 255]
}

pub fn general(mood: Mood) -> Image {
    image(grid(mood).iter().flat_map(|row| row.chars().flat_map(|c| color(c, mood))).collect(), PX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_mood_is_a_full_square_of_known_colours() {
        for mood in [Mood::Stern, Mood::Angry, Mood::Pleased] {
            for row in grid(mood) {
                assert_eq!(row.chars().count(), PX, "{mood:?}: {row}");
                assert!(row.chars().all(|c| c == '.' || color(c, mood)[3] > 0), "{mood:?}: {row}");
            }
        }
        assert_ne!(grid(Mood::Angry), grid(Mood::Pleased));
    }
}
