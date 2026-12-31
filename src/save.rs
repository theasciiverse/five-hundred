//! Settings and the game in progress, as plain text in the state folder. A
//! saved game is the deal and what was done; it is played again by the rules,
//! so a damaged file cannot bring a wrong game.

use std::fs;
use std::io;
use std::path::PathBuf;

use crate::cards::{Card, Cards, SUITS, Suit};
use crate::rules::{Action, Bid, Contract, Match, MisereRule, Phase, Record};

/// The state folder; none when there is no home, and in tests.
pub fn folder() -> Option<PathBuf> {
    if cfg!(test) {
        return None;
    }
    let set = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty());
    let absolute = |path: PathBuf| path.is_absolute().then_some(path);
    let state = set("XDG_STATE_HOME").and_then(|v| absolute(v.into()));
    let base = if cfg!(windows) {
        state.or_else(|| set("LOCALAPPDATA").map(PathBuf::from))
    } else {
        state.or_else(|| set("HOME").map(|home| PathBuf::from(home).join(".local/state")))
    };
    base.map(|base| base.join("five-hundred"))
}

fn write(name: &str, text: &str) -> io::Result<()> {
    let Some(folder) = folder() else {
        return Ok(());
    };
    fs::create_dir_all(&folder)?;
    // Whole or not at all: the old file stays until the new one is complete.
    let draft = folder.join(format!("{name}.new"));
    fs::write(&draft, text)?;
    fs::rename(draft, folder.join(name))
}

fn read(name: &str) -> Option<String> {
    fs::read_to_string(folder()?.join(name)).ok()
}

const GAME: &str = "game.txt";
const SETTINGS: &str = "settings.txt";

pub fn save_game(game: &Match) -> io::Result<()> {
    if game.winner().is_some() {
        return delete_game();
    }
    write(GAME, &to_text(game))
}

fn delete_game() -> io::Result<()> {
    let Some(folder) = folder() else {
        return Ok(());
    };
    match fs::remove_file(folder.join(GAME)) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

pub fn load_game() -> Option<Match> {
    from_text(&read(GAME)?)
}

fn suit_text(suit: Option<Suit>) -> &'static str {
    suit.map_or("-", Suit::name)
}

fn suit_from(text: &str) -> Option<Option<Suit>> {
    match text {
        "-" => Some(None),
        name => SUITS.into_iter().find(|s| s.name() == name).map(Some),
    }
}

fn bid_text(bid: Bid) -> String {
    match bid {
        Bid::Tricks(n, suit) => format!("{n}/{}", suit_text(suit)),
        Bid::Misere => "misere".into(),
        Bid::OpenMisere => "open".into(),
    }
}

fn bid_from(text: &str) -> Option<Bid> {
    Bid::all().find(|&bid| bid_text(bid) == text)
}

pub fn to_text(game: &Match) -> String {
    let mut text = String::from("five-hundred 1\n");
    let mut line = |words: Vec<String>| {
        text += &words.join(" ");
        text.push('\n');
    };
    line(vec![
        "misere".into(),
        misere_text(game.misere_rule()).into(),
    ]);
    // A finished hand is among the records already; its actions bring it back.
    let done = usize::from(game.phase() == Phase::Done);
    for record in &game.records()[..game.records().len() - done] {
        let (bid, by) = match record.contract {
            Some(contract) => (bid_text(contract.bid), contract.by),
            None => ("-".into(), 0),
        };
        let mut words = vec!["hand".into(), bid, by.to_string(), record.taken.to_string()];
        words.extend(record.points.map(|n| n.to_string()));
        line(words);
    }
    line(vec!["dealer".into(), game.dealer().to_string()]);
    let numbers = |cards: &mut dyn Iterator<Item = Card>| -> Vec<String> {
        cards.map(|card| card.number().to_string()).collect()
    };
    let mut words = vec!["deal".to_string()];
    words.extend(numbers(&mut game.deal().iter().copied()));
    line(words);
    for &action in game.actions() {
        line(match action {
            Action::Pass => vec!["pass".into()],
            Action::Bid(bid) => vec!["bid".into(), bid_text(bid)],
            Action::Discard(cards) => {
                let mut words = vec!["discard".to_string()];
                words.extend(numbers(&mut cards.iter()));
                words
            }
            Action::Joker(suit) => vec!["joker".into(), suit_text(suit).into()],
            Action::Play(card, name) => {
                vec![
                    "play".into(),
                    card.number().to_string(),
                    suit_text(name).into(),
                ]
            }
        });
    }
    text
}

pub fn from_text(text: &str) -> Option<Match> {
    let mut lines = text.lines();
    if lines.next()? != "five-hundred 1" {
        return None;
    }
    let card = |word: &&str| word.parse().ok().and_then(Card::from_number);
    let mut rule = MisereRule::default();
    let mut dealer = 0;
    let mut records: Vec<Record> = Vec::new();
    let mut game: Option<Match> = None;
    for line in lines {
        let words: Vec<&str> = line.split_whitespace().collect();
        let (&first, rest) = words.split_first()?;
        if let Some(game) = &mut game {
            let action = match (first, rest) {
                ("pass", []) => Action::Pass,
                ("bid", [bid]) => Action::Bid(bid_from(bid)?),
                ("discard", cards) => {
                    Action::Discard(cards.iter().map(card).collect::<Option<Cards>>()?)
                }
                ("joker", [suit]) => Action::Joker(suit_from(suit)?),
                ("play", [number, name]) => Action::Play(card(number)?, suit_from(name)?),
                _ => return None,
            };
            game.act(action).ok()?;
            continue;
        }
        match (first, rest) {
            ("misere", [text]) => rule = misere_from(text)?,
            ("hand", [bid, by, taken, us, them]) => {
                let points: [i32; 2] = [us.parse().ok()?, them.parse().ok()?];
                let before = records.last().map_or([0; 2], |r| r.scores);
                let by: usize = by.parse().ok().filter(|&by| by < 4)?;
                let contract = match *bid {
                    "-" => None,
                    text => Some(Contract {
                        bid: bid_from(text)?,
                        by,
                    }),
                };
                if points.iter().any(|n| n.abs() > 520) {
                    return None;
                }
                records.push(Record {
                    contract,
                    taken: taken.parse().ok()?,
                    points,
                    scores: [before[0] + points[0], before[1] + points[1]],
                });
            }
            ("dealer", [seat]) => dealer = seat.parse().ok().filter(|&seat| seat < 4)?,
            ("deal", cards) => {
                let cards: Vec<Card> = cards.iter().map(card).collect::<Option<_>>()?;
                let all: Cards = cards.iter().copied().collect();
                if cards.len() != 43 || all.len() != 43 {
                    return None;
                }
                game = Some(Match::with(
                    dealer,
                    rule,
                    std::mem::take(&mut records),
                    cards,
                ));
            }
            _ => return None,
        }
    }
    game
}

/// Time the computer players and the cards take.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pace {
    Slow,
    #[default]
    Normal,
    Quick,
    Instant,
}

impl Pace {
    pub const ALL: [Pace; 4] = [Pace::Slow, Pace::Normal, Pace::Quick, Pace::Instant];

    pub fn name(self) -> &'static str {
        ["slow", "normal", "quick", "instant"][self as usize]
    }

    pub fn next(self) -> Self {
        Self::ALL[(self as usize + 1) % 4]
    }
}

const MISERE_RULES: [(MisereRule, &str); 3] = [
    (MisereRule::AfterSeven, "after-seven"),
    (MisereRule::AnyTime, "any-time"),
    (MisereRule::Never, "never"),
];

fn misere_text(rule: MisereRule) -> &'static str {
    MISERE_RULES[rule as usize].1
}

fn misere_from(text: &str) -> Option<MisereRule> {
    MISERE_RULES.iter().find(|r| r.1 == text).map(|r| r.0)
}

pub fn next_misere(rule: MisereRule) -> MisereRule {
    MISERE_RULES[(rule as usize + 1) % 3].0
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    pub pace: Pace,
    /// Wait for a key after every trick.
    pub wait: bool,
    pub four_colors: bool,
    pub sound: bool,
    /// For the next new game.
    pub misere: MisereRule,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            pace: Pace::Normal,
            wait: false,
            four_colors: false,
            sound: true,
            misere: MisereRule::default(),
        }
    }
}

impl Settings {
    pub fn load() -> Self {
        read(SETTINGS).map_or_else(Self::default, |text| Self::from_text(&text))
    }

    pub fn save(&self) -> io::Result<()> {
        write(SETTINGS, &self.to_text())
    }

    fn to_text(self) -> String {
        format!(
            "pace {}\nwait {}\nfour-colors {}\nsound {}\nmisere {}\n",
            self.pace.name(),
            self.wait,
            self.four_colors,
            self.sound,
            misere_text(self.misere)
        )
    }

    /// Lines that make no sense are skipped.
    fn from_text(text: &str) -> Self {
        let mut found = Self::default();
        for line in text.lines() {
            let Some((name, value)) = line.split_once(' ') else {
                continue;
            };
            let yes = value == "true";
            match name {
                "pace" => {
                    let pace = Pace::ALL.into_iter().find(|pace| pace.name() == value);
                    found.pace = pace.unwrap_or_default();
                }
                "wait" => found.wait = yes,
                "four-colors" => found.four_colors = yes,
                "sound" => found.sound = yes,
                "misere" => found.misere = misere_from(value).unwrap_or_default(),
                _ => {}
            }
        }
        found
    }
}

/// A saved game in a few words, for the menu.
pub fn summary(game: &Match) -> String {
    let scores = game.records().last().map_or([0; 2], |r| r.scores);
    let hand = game.records().len() + usize::from(game.phase() != Phase::Done);
    format!("hand {hand}, you {}, they {}", scores[0], scores[1])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai;
    use crate::cards::Random;

    #[test]
    fn a_saved_game_comes_back_as_it_was() {
        let mut random = Random::new(11);
        let mut game = Match::new(2, MisereRule::AnyTime, &mut random);
        for _ in 0..2 {
            while game.phase() != Phase::Done {
                let back = from_text(&to_text(&game)).unwrap();
                assert_eq!(format!("{:?}", back.view(0)), format!("{:?}", game.view(0)));
                assert_eq!(back.records(), game.records());
                game.act(ai::choose(&game.view(game.turn()))).unwrap();
            }
            let back = from_text(&to_text(&game)).unwrap();
            assert_eq!(back.records(), game.records());
            game.next_hand(&mut random);
        }
    }

    #[test]
    fn a_damaged_game_is_refused() {
        let game = Match::new(0, MisereRule::default(), &mut Random::new(3));
        let text = to_text(&game);
        assert!(from_text(&text).is_some());
        for bad in [
            "".to_string(),
            text.replace("deal ", "deal 1 "),
            text.clone() + "play 3 -\n",
            text.clone() + "bid 11/-\n",
            text.clone() + "\n",
        ] {
            assert!(from_text(&bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn settings_come_back() {
        let settings = Settings {
            pace: Pace::Quick,
            wait: true,
            four_colors: true,
            sound: false,
            misere: MisereRule::Never,
        };
        assert_eq!(Settings::from_text(&settings.to_text()), settings);
        assert_eq!(Settings::from_text("pace silly\n\nx"), Settings::default());
        assert_eq!(folder(), None, "tests leave the real folder alone");
    }
}
