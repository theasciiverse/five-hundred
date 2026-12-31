//! What is drawn on the cards. All of it is our own.

use crate::cards::{ACE, Card, JACK, JOKER, Suit};

/// Card sizes in cells, frame included.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Size {
    Small,
    Medium,
    Large,
    Huge,
}

impl Size {
    pub const ALL: [Size; 4] = [Size::Small, Size::Medium, Size::Large, Size::Huge];

    pub fn width(self) -> i32 {
        [7, 9, 11, 15][self as usize]
    }

    pub fn height(self) -> i32 {
        [5, 7, 9, 11][self as usize]
    }
}

/// Colors of the pictures; what they look like is up to the theme.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ink {
    /// The color of the card's suit.
    Suit,
    Gold,
    Skin,
    Hair,
    Dark,
    Light,
    Sky,
    Wing,
}

#[derive(Clone, Copy, Debug)]
pub enum Dab {
    Letter(char, Ink),
    /// Upper and lower half of the cell; none shows the card.
    Halves(Option<Ink>, Option<Ink>),
}

pub struct Face {
    pub width: usize,
    cells: Vec<Option<Dab>>,
}

impl Face {
    pub fn get(&self, x: usize, y: usize) -> Option<Dab> {
        self.cells.get(y * self.width + x).copied().flatten()
    }

    fn set(&mut self, x: usize, y: usize, dab: Dab) {
        if x < self.width
            && let Some(cell) = self.cells.get_mut(y * self.width + x)
        {
            *cell = Some(dab);
        }
    }

    fn write(&mut self, x: usize, y: usize, text: &str) {
        for (i, letter) in text.chars().enumerate() {
            self.set(x + i, y, Dab::Letter(letter, Ink::Suit));
        }
    }

    /// A picture of letters, two lines of it to a line of cells.
    fn picture(&mut self, x: usize, y: usize, lines: &[&str]) {
        for (row, pair) in lines.chunks(2).enumerate() {
            let ink = |line: Option<&&str>, col: usize| {
                line.and_then(|l| l.as_bytes().get(col))
                    .and_then(|b| match b {
                        b'r' => Some(Ink::Suit),
                        b'g' => Some(Ink::Gold),
                        b's' => Some(Ink::Skin),
                        b'h' => Some(Ink::Hair),
                        b'k' => Some(Ink::Dark),
                        b'w' => Some(Ink::Light),
                        b'a' => Some(Ink::Sky),
                        b'n' => Some(Ink::Wing),
                        _ => None,
                    })
            };
            for col in 0..pair[0].len() {
                let halves = (ink(pair.first(), col), ink(pair.get(1), col));
                if halves != (None, None) {
                    self.set(x + col, y + row, Dab::Halves(halves.0, halves.1));
                }
            }
        }
    }
}

const KING: [&str; 10] = [
    "g.g.g", "ggggg", "hsssh", "hksks", "sssss", "hhshh", ".hhh.", "rrhrr", "rgwgr", "rrgrr",
];
const QUEEN: [&str; 10] = [
    "..g..", "g.g.g", "hhhhh", "hsssh", "hksks", "hsssh", "hhshh", ".wsw.", "rwgwr", "rrrrr",
];
const KNAVE: [&str; 10] = [
    "...ww", "rrrw.", "rrrrr", "hsssh", "hksks", ".sss.", "..s..", "ggwgg", "rgrgr", "rgrgr",
];
const KING_LARGE: [&str; 14] = [
    "g..g..g", "gg.g.gg", "ggggggg", "grgrgrg", "hsssssh", "hsksksh", "hsssssh", "hhssshh",
    "hhhshhh", ".hhhhh.", "rrhhhrr", "rwrhrwr", "rgrwrgr", "rgrwrgr",
];
const QUEEN_LARGE: [&str; 14] = [
    "...g...", "g.ggg.g", "ggrgrgg", ".hhhhh.", "hhssshh", "hsssssh", "hsksksh", "hsssssh",
    "hhsrshh", "hhssshh", ".wwsww.", "rrwgwrr", "rrrwrrr", "rgrrrgr",
];
const KNAVE_LARGE: [&str; 14] = [
    ".....ww", "..rrww.", ".rrrrw.", "rrrrrrr", "ggggggg", "hsssssh", "hsksksh", "hsssssh",
    "hsssssh", "..srs..", "..sss..", "ggwswgg", "rgrwrgr", "rgrgrgr",
];
/// A kookaburra: Australian packs of 500 have one on the joker.
const BIRD: [&str; 10] = [
    "aaaaaa", "awwwaa", "wwwwwa", "nnkwkk", "wwwwgg", "awwwaa", "nnwwwa", "nnnwwa", "annwaa",
    "nnkkkk",
];
const BIRD_LARGE: [&str; 14] = [
    "aaaaaaaa", "aawwwaaa", "awnnwwaa", "wwwwwwwa", "nnnkwkkk", "wwwwwggg", "awwwwaaa", "nnwwwwaa",
    "nnnwwwwa", "nnnnwwwa", "annnnwwa", "aannnwaa", "kkkkkkkk", "nnaaaaaa",
];

const BIG_PIPS: [[&str; 6]; 4] = [
    [
        "...r...", "..rrr..", ".rrrrr.", "rrrrrrr", "rr.r.rr", "..rrr..",
    ],
    [
        "..rrr..", "..rrr..", "rr.r.rr", "rrrrrrr", "rr.r.rr", "..rrr..",
    ],
    [
        "...r...", "..rrr..", ".rrrrr.", ".rrrrr.", "..rrr..", "...r...",
    ],
    [
        ".rr.rr.", "rrrrrrr", "rrrrrrr", ".rrrrr.", "..rrr..", "...r...",
    ],
];

/// Places of the pips: column 0 to 2, and height as a share of the card.
fn pips(rank: u8) -> Vec<(usize, f32)> {
    let sides = |heights: &[f32]| -> Vec<(usize, f32)> {
        heights.iter().flat_map(|&y| [(0, y), (2, y)]).collect()
    };
    let (mut places, middle): (_, &[f32]) = match rank {
        4 => (sides(&[0.0, 1.0]), &[]),
        5 => (sides(&[0.0, 1.0]), &[0.5]),
        6 => (sides(&[0.0, 0.5, 1.0]), &[]),
        7 => (sides(&[0.0, 0.5, 1.0]), &[0.25]),
        8 => (sides(&[0.0, 0.5, 1.0]), &[0.25, 0.75]),
        9 => (sides(&[0.0, 0.333, 0.667, 1.0]), &[0.5]),
        _ => (sides(&[0.0, 0.333, 0.667, 1.0]), &[0.167, 0.833]),
    };
    places.extend(middle.iter().map(|&y| (1, y)));
    places
}

/// The inside of a card's frame. `symbol` draws the suits.
pub fn face(card: Card, size: Size, symbol: impl Fn(Suit) -> char) -> Face {
    let (width, height) = (size.width() as usize - 2, size.height() as usize - 2);
    let mut face = Face {
        width,
        cells: vec![None; width * height],
    };
    let small = size == Size::Small;
    let Some(suit) = card.suit() else {
        if small {
            face.write(0, 0, "JOKER");
            face.picture(0, 1, &["awwaa", "wkwgg", "nwwaa", "nnwaa"]);
            return face;
        }
        for (y, letter) in "JOKER".chars().enumerate() {
            face.set(0, y, Dab::Letter(letter, Ink::Suit));
        }
        match size {
            Size::Medium => face.picture(1, 0, &BIRD),
            Size::Large => face.picture(1, 0, &BIRD_LARGE),
            _ => face.picture(3, 1, &BIRD_LARGE),
        }
        return face;
    };
    let symbol = symbol(suit);
    let rank = card.rank_text();
    let end = width - rank.len();
    if small {
        face.write(0, 0, &format!("{rank}{symbol}"));
        face.write(end - 1, 2, &format!("{symbol}{rank}"));
        let middle = match card.rank() {
            JACK => '♞',
            12 => '♛',
            13 => '♚',
            _ => symbol,
        };
        face.write(2, 1, &middle.to_string());
        return face;
    }
    match card.rank() {
        ACE => {
            let (x, y) = ((width - 7) / 2, (height - 3) / 2);
            face.picture(x, y, &BIG_PIPS[suit as usize]);
        }
        rank @ JACK..=13 => {
            let which = (rank - JACK) as usize;
            if size == Size::Medium {
                face.picture(1, 0, [&KNAVE, &QUEEN, &KING][which]);
            } else {
                let picture = [&KNAVE_LARGE, &QUEEN_LARGE, &KING_LARGE][which];
                face.picture((width - 7) / 2, (height - 7) / 2, picture);
            }
        }
        rank => {
            let columns = [[2, 3, 4], [2, 4, 6], [3, 6, 9]][size as usize - 1];
            for (column, y) in pips(rank) {
                let y = (y * (height - 1) as f32).round() as usize;
                face.set(columns[column], y, Dab::Letter(symbol, Ink::Suit));
            }
        }
    }
    face.write(0, 0, rank);
    face.write(0, 1, &symbol.to_string());
    face.write(end, height - 1, rank);
    face.write(width - 1, height - 2, &symbol.to_string());
    face
}

/// The joker is no suit's card, and drawn in a color of its own.
pub fn is_red(card: Card) -> bool {
    card != JOKER && card.suit().is_some_and(Suit::red)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::pack;

    #[test]
    fn every_card_has_its_number_of_pips() {
        for size in [Size::Medium, Size::Large, Size::Huge] {
            for card in pack().iter().filter(|card| card.rank() <= 10) {
                let face = face(card, size, Suit::symbol);
                let symbol = card.suit().unwrap().symbol();
                let count = face
                    .cells
                    .iter()
                    .filter(|dab| matches!(dab, Some(Dab::Letter(s, _)) if *s == symbol))
                    .count();
                // Two more stand under the numbers in the corners.
                assert_eq!(count, card.rank() as usize + 2, "{card} {size:?}");
            }
        }
    }

    #[test]
    fn pictures_have_even_lines() {
        for picture in [KING, QUEEN, KNAVE, BIRD] {
            assert!(picture.iter().all(|line| line.len() == picture[0].len()));
        }
        for picture in [KING_LARGE, QUEEN_LARGE, KNAVE_LARGE, BIRD_LARGE] {
            for line in picture {
                assert_eq!(line.len(), picture[0].len(), "{line}");
            }
        }
    }
}
