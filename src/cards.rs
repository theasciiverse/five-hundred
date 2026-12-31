//! Cards, sets of cards and a small random number generator.

use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Suit {
    Spades,
    Clubs,
    Diamonds,
    Hearts,
}

/// In the order of bidding, lowest first.
pub const SUITS: [Suit; 4] = [Suit::Spades, Suit::Clubs, Suit::Diamonds, Suit::Hearts];

impl Suit {
    pub fn red(self) -> bool {
        matches!(self, Suit::Diamonds | Suit::Hearts)
    }

    /// The other suit of the same color.
    pub fn sister(self) -> Suit {
        match self {
            Suit::Spades => Suit::Clubs,
            Suit::Clubs => Suit::Spades,
            Suit::Diamonds => Suit::Hearts,
            Suit::Hearts => Suit::Diamonds,
        }
    }

    pub fn symbol(self) -> char {
        ['♠', '♣', '♦', '♥'][self as usize]
    }

    pub fn name(self) -> &'static str {
        ["spades", "clubs", "diamonds", "hearts"][self as usize]
    }

    fn bit(self) -> u8 {
        1 << self as u8
    }
}

/// A few of the four suits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct SuitSet(u8);

impl SuitSet {
    pub fn add(&mut self, suit: Suit) {
        self.0 |= suit.bit();
    }

    pub fn has(self, suit: Suit) -> bool {
        self.0 & suit.bit() != 0
    }

    pub fn all(self) -> bool {
        self.0 == 15
    }
}

pub const JACK: u8 = 11;
pub const ACE: u8 = 14;

/// A card: suit times 11 plus rank less 4, with 44 for the joker.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Card(u8);

pub const JOKER: Card = Card(44);

impl Card {
    pub fn new(suit: Suit, rank: u8) -> Self {
        debug_assert!((4..=ACE).contains(&rank));
        Self(suit as u8 * 11 + rank - 4)
    }

    /// The suit printed on the card; none for the joker.
    pub fn suit(self) -> Option<Suit> {
        SUITS.get(self.0 as usize / 11).copied()
    }

    /// 4 to 14, the ace being 14; 15 for the joker.
    pub fn rank(self) -> u8 {
        if self == JOKER { 15 } else { self.0 % 11 + 4 }
    }

    pub fn rank_text(self) -> &'static str {
        [
            "4", "5", "6", "7", "8", "9", "10", "J", "Q", "K", "A", "Joker",
        ][self.rank() as usize - 4]
    }

    pub fn number(self) -> u8 {
        self.0
    }

    /// The card with this number, when the pack has it.
    pub fn from_number(number: u8) -> Option<Self> {
        let card = Self(number);
        (number <= JOKER.0 && pack().has(card)).then_some(card)
    }
}

impl fmt::Display for Card {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(self.rank_text())?;
        match self.suit() {
            Some(suit) => write!(f, "{}", suit.symbol()),
            None => Ok(()),
        }
    }
}

impl fmt::Debug for Card {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

/// A set of cards.
#[derive(Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Cards(u64);

impl Cards {
    pub const EMPTY: Self = Self(0);

    pub fn has(self, card: Card) -> bool {
        self.0 >> card.0 & 1 == 1
    }

    pub fn add(&mut self, card: Card) {
        self.0 |= 1 << card.0;
    }

    pub fn remove(&mut self, card: Card) {
        self.0 &= !(1 << card.0);
    }

    pub fn len(self) -> usize {
        self.0.count_ones() as usize
    }

    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub fn with(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub fn without(self, other: Self) -> Self {
        Self(self.0 & !other.0)
    }

    pub fn iter(self) -> impl Iterator<Item = Card> {
        let mut left = self.0;
        std::iter::from_fn(move || {
            (left != 0).then(|| {
                let card = Card(left.trailing_zeros() as u8);
                left &= left - 1;
                card
            })
        })
    }

    pub fn keep(self, mut good: impl FnMut(Card) -> bool) -> Self {
        self.iter().filter(|&card| good(card)).collect()
    }

    pub fn bits(self) -> u64 {
        self.0
    }
}

impl FromIterator<Card> for Cards {
    fn from_iter<I: IntoIterator<Item = Card>>(cards: I) -> Self {
        let mut set = Self::EMPTY;
        cards.into_iter().for_each(|card| set.add(card));
        set
    }
}

impl fmt::Debug for Cards {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.debug_set().entries(self.iter()).finish()
    }
}

/// The 43 cards: 5 to ace in the black suits, 4 to ace in the red ones, and
/// the joker.
pub fn pack() -> Cards {
    let mut cards = Cards((1 << 45) - 1);
    cards.remove(Card::new(Suit::Spades, 4));
    cards.remove(Card::new(Suit::Clubs, 4));
    cards
}

/// SplitMix64, by Sebastiano Vigna, public domain.
pub struct Random(u64);

impl Random {
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    pub fn below(&mut self, end: usize) -> usize {
        ((u128::from(self.next()) * end as u128) >> 64) as usize
    }

    pub fn shuffle<T>(&mut self, items: &mut [T]) {
        for i in (1..items.len()).rev() {
            items.swap(i, self.below(i + 1));
        }
    }
}
