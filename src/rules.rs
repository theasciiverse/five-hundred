//! The rules of 500 as four people play it in Australia, after
//! <https://pagat.com/euchre/500.html>. `Match` holds the hidden hands and
//! gives them to nobody: players and the screen get a `View` from one seat.

use std::fmt;

use crate::cards::{Card, Cards, JACK, JOKER, Random, SUITS, Suit, SuitSet, pack};

/// 0 south, 1 west, 2 north, 3 east: clockwise, the way the turn goes.
pub type Seat = usize;
pub const SOUTH: Seat = 0;
pub const NORTH: Seat = 2;
pub const SEAT_NAMES: [&str; 4] = ["You", "West", "North", "East"];

/// 0 for south and north, 1 for west and east.
pub fn side(seat: Seat) -> usize {
    seat % 2
}

pub fn partner(seat: Seat) -> Seat {
    (seat + 2) % 4
}

pub fn left(seat: Seat) -> Seat {
    (seat + 1) % 4
}

pub const GOAL: i32 = 500;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Bid {
    /// Tricks, 6 to 10, and the trump suit; no suit is no trumps.
    Tricks(u8, Option<Suit>),
    Misere,
    OpenMisere,
}

impl Bid {
    /// All bids, lowest first.
    pub fn all() -> impl Iterator<Item = Bid> {
        let strain = |s: usize| SUITS.get(s).copied();
        let mut bids: Vec<Bid> = (6..=10)
            .flat_map(|n| (0..5).map(move |s| Bid::Tricks(n, strain(s))))
            .chain([Bid::Misere, Bid::OpenMisere])
            .collect();
        bids.sort_by_key(|bid| bid.height());
        bids.into_iter()
    }

    /// Where the bid stands among the others. Misère lies between seven no
    /// trumps and eight spades, open misère between ten diamonds and ten hearts.
    pub fn height(self) -> u8 {
        match self {
            Bid::Tricks(n, suit) => (n - 6) * 10 + suit.map_or(4, |s| s as u8) * 2,
            Bid::Misere => 19,
            Bid::OpenMisere => 45,
        }
    }

    /// The Avondale table.
    pub fn value(self) -> i32 {
        match self {
            Bid::Tricks(n, suit) => {
                40 + 100 * (i32::from(n) - 6) + 20 * suit.map_or(4, |s| s as i32)
            }
            Bid::Misere => 250,
            Bid::OpenMisere => 500,
        }
    }

    pub fn trump(self) -> Option<Suit> {
        match self {
            Bid::Tricks(_, suit) => suit,
            _ => None,
        }
    }

    pub fn misere(self) -> bool {
        !matches!(self, Bid::Tricks(..))
    }

    pub fn words(self) -> String {
        match self {
            Bid::Tricks(n, suit) => {
                let n = ["six", "seven", "eight", "nine", "ten"][n as usize - 6];
                format!("{n} {}", suit.map_or("no trumps", Suit::name))
            }
            Bid::Misere => "misère".into(),
            Bid::OpenMisere => "open misère".into(),
        }
    }
}

impl fmt::Display for Bid {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Bid::Tricks(n, Some(suit)) => write!(f, "{n}{}", suit.symbol()),
            Bid::Tricks(n, None) => write!(f, "{n}NT"),
            Bid::Misere => f.write_str("Misère"),
            Bid::OpenMisere => f.write_str("Open mis."),
        }
    }
}

/// When misère may be bid; open misère may be bid at any time.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MisereRule {
    /// Only while the highest bid is a bid of seven.
    #[default]
    AfterSeven,
    AnyTime,
    /// Neither misère nor open misère.
    Never,
}

/// Whether `bid` may follow `high`, the highest bid so far.
pub fn may_bid(bid: Bid, high: Option<Bid>, rule: MisereRule) -> bool {
    high.is_none_or(|high| bid.height() > high.height())
        && match (bid, rule) {
            (Bid::Misere | Bid::OpenMisere, MisereRule::Never) => false,
            (Bid::Misere, MisereRule::AfterSeven) => matches!(high, Some(Bid::Tricks(7, _))),
            _ => true,
        }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Contract {
    pub bid: Bid,
    pub by: Seat,
}

/// A complete trick, or the one being played.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Trick {
    cards: [Option<(Seat, Card)>; 4],
    /// The suit to follow; none before the lead, and when the joker is led to
    /// the last trick.
    pub led: Option<Suit>,
}

impl Trick {
    pub fn cards(&self) -> impl DoubleEndedIterator<Item = (Seat, Card)> + '_ {
        self.cards.iter().flatten().copied()
    }

    pub fn len(&self) -> usize {
        self.cards().count()
    }

    pub fn is_empty(&self) -> bool {
        self.cards[0].is_none()
    }

    pub fn by(&self, seat: Seat) -> Option<Card> {
        self.cards().find(|&(s, _)| s == seat).map(|(_, card)| card)
    }
}

/// Everything about the play of a hand that all four can see.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Table {
    pub contract: Contract,
    /// The suit the contractor gave the joker in a hand without trumps.
    pub joker_suit: Option<Suit>,
    pub trick: Trick,
    pub turn: Seat,
    /// Tricks won by each seat.
    pub taken: [u8; 4],
    /// Suits that have been led to a trick.
    pub led: SuitSet,
    /// Suits each seat has shown not to have.
    pub voids: [SuitSet; 4],
    /// Seats that would have had to play the joker if they had it.
    pub no_joker: [bool; 4],
    pub played: Cards,
    pub last: Option<(Trick, Seat)>,
}

impl Table {
    pub fn new(contract: Contract, joker_suit: Option<Suit>) -> Self {
        Self {
            contract,
            joker_suit,
            trick: Trick::default(),
            turn: contract.by,
            taken: [0; 4],
            led: SuitSet::default(),
            voids: [SuitSet::default(); 4],
            no_joker: [false; 4],
            played: Cards::EMPTY,
            last: None,
        }
    }

    pub fn trump(&self) -> Option<Suit> {
        self.contract.bid.trump()
    }

    /// The suit a card belongs to in this contract; none for a joker that
    /// belongs to no suit.
    pub fn suit(&self, card: Card) -> Option<Suit> {
        suit_in(card, self.trump(), self.joker_suit)
    }

    /// Whether this card is a joker without a suit.
    pub fn free_joker(&self, card: Card) -> bool {
        card == JOKER && self.suit(card).is_none()
    }

    /// How strong a card is in a trick to which `led` was led; 0 cannot win.
    pub fn power(&self, card: Card, led: Option<Suit>) -> u8 {
        if self.free_joker(card) {
            return 100;
        }
        let suit = self.suit(card);
        if suit == self.trump() {
            // Right bower, left bower, then the ace.
            let bower = card.rank() == JACK;
            50 + match card.suit() {
                None => 20,
                Some(own) if bower => 16 + u8::from(Some(own) == suit),
                Some(_) => card.rank(),
            }
        } else if suit == led {
            card.rank()
        } else {
            0
        }
    }

    /// The seat out of play: the partner of somebody who plays misère.
    pub fn sits_out(&self) -> Option<Seat> {
        self.contract
            .bid
            .misere()
            .then(|| partner(self.contract.by))
    }

    pub fn players(&self) -> usize {
        if self.contract.bid.misere() { 3 } else { 4 }
    }

    pub fn tricks_played(&self) -> usize {
        self.taken.iter().map(|&n| n as usize).sum()
    }

    pub fn side_taken(&self, side: usize) -> u8 {
        self.taken[side] + self.taken[side + 2]
    }

    /// Cards a seat still holds.
    pub fn count(&self, seat: Seat) -> usize {
        10 - if self.sits_out() == Some(seat) {
            0
        } else {
            self.tricks_played() + usize::from(self.trick.by(seat).is_some())
        }
    }

    /// Who wins the trick as it stands.
    pub fn winning(&self) -> Option<(Seat, Card)> {
        self.trick
            .cards()
            .max_by_key(|&(_, card)| self.power(card, self.trick.led))
    }

    /// The cards that may be played from this hand now.
    pub fn legal(&self, hand: Cards) -> Cards {
        if self.trick.is_empty() {
            let joker_may_lead = hand.len() == 1 || !self.led.all();
            return hand.keep(|card| !self.free_joker(card) || joker_may_lead);
        }
        // The joker was led to the last trick.
        let Some(led) = self.trick.led else {
            return hand;
        };
        let follow = hand.keep(|card| self.suit(card) == Some(led));
        if !follow.is_empty() {
            follow
        } else if self.contract.bid.misere() && hand.keep(|c| self.free_joker(c)).len() == 1 {
            Cards::from_iter([JOKER])
        } else {
            hand
        }
    }

    /// Whether leading this card needs the name of a suit, being a joker that
    /// belongs to none. To the last trick it does not matter any more.
    pub fn needs_name(&self, card: Card, hand: Cards) -> bool {
        self.trick.is_empty() && self.free_joker(card) && hand.len() > 1
    }

    /// Puts a card that has been checked on the table. True when that ends the
    /// trick.
    pub fn play(&mut self, card: Card, name: Option<Suit>) -> bool {
        let seat = self.turn;
        if self.trick.is_empty() {
            self.trick.led = self.suit(card).or(name);
            if let Some(led) = self.trick.led {
                self.led.add(led);
            }
        } else if let Some(led) = self.trick.led
            && self.suit(card) != Some(led)
        {
            self.voids[seat].add(led);
            if self.contract.bid.misere() && !self.free_joker(card) {
                self.no_joker[seat] = true;
            }
        }
        let place = self.trick.len();
        self.trick.cards[place] = Some((seat, card));
        self.played.add(card);
        if place + 1 < self.players() {
            self.turn = left(seat);
            if self.sits_out() == Some(self.turn) {
                self.turn = left(self.turn);
            }
            return false;
        }
        let winner = self.winning().map_or(seat, |(seat, _)| seat);
        self.taken[winner] += 1;
        self.last = Some((self.trick, winner));
        self.trick = Trick::default();
        self.turn = winner;
        true
    }

    /// Whether the hand is over. A misère is as soon as its player has a trick.
    pub fn over(&self) -> bool {
        self.tricks_played() == 10 || self.contract.bid.misere() && self.taken[self.contract.by] > 0
    }

    pub fn made(&self) -> bool {
        let taken = self.side_taken(side(self.contract.by));
        match self.contract.bid {
            Bid::Tricks(n, _) => taken >= n,
            _ => taken == 0,
        }
    }

    /// Points of a finished hand for the contractor's side and the other one.
    pub fn points(&self) -> (i32, i32) {
        let bid = self.contract.bid;
        let taken = self.side_taken(side(self.contract.by));
        let others = if bid.misere() {
            0
        } else {
            10 * i32::from(self.side_taken(1 - side(self.contract.by)))
        };
        let value = bid.value();
        let own = if !self.made() {
            -value
        } else if taken == 10 {
            value.max(250)
        } else {
            value
        };
        (own, others)
    }
}

/// The suit a card belongs to with these trumps.
pub fn suit_in(card: Card, trump: Option<Suit>, joker_suit: Option<Suit>) -> Option<Suit> {
    match (card.suit(), trump) {
        (None, Some(trump)) => Some(trump),
        (None, None) => joker_suit,
        (Some(suit), Some(trump)) if card.rank() == JACK && suit == trump.sister() => Some(trump),
        (suit, _) => suit,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Pass,
    Bid(Bid),
    /// Three cards face down after taking the kitty.
    Discard(Cards),
    /// The contractor's joker belongs to this suit, or to none.
    Joker(Option<Suit>),
    /// A card, and the suit asked for when it is a joker that is led.
    Play(Card, Option<Suit>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Auction,
    /// The contractor has the kitty and puts three cards away.
    Kitty,
    /// The contractor may give the joker a suit.
    Joker,
    Play,
    /// The hand has been scored, or all four passed.
    Done,
}

/// One seat's calls in the auction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Call {
    Pass,
    Bid(Bid),
}

/// What a seat knows. This is all that players, people and computers alike, are
/// given: it has no field for a hidden hand.
#[derive(Clone, Debug)]
pub struct View {
    pub seat: Seat,
    pub phase: Phase,
    pub dealer: Seat,
    pub turn: Seat,
    pub hand: Cards,
    /// The contractor's own three cards put away; empty for all others.
    pub away: Cards,
    pub calls: Vec<(Seat, Call)>,
    pub contract: Option<Contract>,
    pub table: Option<Table>,
    /// The hand lying open in an open misère.
    pub open: Option<Cards>,
    pub scores: [i32; 2],
    pub misere_rule: MisereRule,
}

impl View {
    pub fn high(&self) -> Option<Bid> {
        high(&self.calls).map(|contract| contract.bid)
    }

    pub fn last_call(&self, seat: Seat) -> Option<Call> {
        self.calls.iter().rev().find(|c| c.0 == seat).map(|c| c.1)
    }

    pub fn may_bid(&self, bid: Bid) -> bool {
        may_bid(bid, self.high(), self.misere_rule)
    }

    pub fn legal(&self) -> Cards {
        match &self.table {
            Some(table) if self.phase == Phase::Play && self.turn == self.seat => {
                table.legal(self.hand)
            }
            _ => Cards::EMPTY,
        }
    }
}

fn high(calls: &[(Seat, Call)]) -> Option<Contract> {
    calls.iter().rev().find_map(|&(by, call)| match call {
        Call::Bid(bid) => Some(Contract { bid, by }),
        Call::Pass => None,
    })
}

/// One line of the score sheet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Record {
    /// None when all four passed.
    pub contract: Option<Contract>,
    pub taken: u8,
    /// Points for south and north, and for west and east.
    pub points: [i32; 2],
    pub scores: [i32; 2],
}

/// A game to 500, with the hand being played.
pub struct Match {
    hands: [Cards; 4],
    kitty: Cards,
    away: Cards,
    deal: Vec<Card>,
    phase: Phase,
    dealer: Seat,
    turn: Seat,
    calls: Vec<(Seat, Call)>,
    contract: Option<Contract>,
    table: Option<Table>,
    scores: [i32; 2],
    records: Vec<Record>,
    misere_rule: MisereRule,
    /// What was done in this hand, for the saved game.
    actions: Vec<Action>,
}

impl Match {
    pub fn new(dealer: Seat, rule: MisereRule, random: &mut Random) -> Self {
        Self::with(dealer, rule, Vec::new(), shuffled(random))
    }

    /// Goes on after these hands with this deal.
    pub fn with(dealer: Seat, rule: MisereRule, records: Vec<Record>, deal: Vec<Card>) -> Self {
        let mut game = Self {
            hands: [Cards::EMPTY; 4],
            kitty: Cards::EMPTY,
            away: Cards::EMPTY,
            deal: Vec::new(),
            phase: Phase::Done,
            dealer,
            turn: dealer,
            calls: Vec::new(),
            contract: None,
            table: None,
            scores: records.last().map_or([0; 2], |r| r.scores),
            records,
            misere_rule: rule,
            actions: Vec::new(),
        };
        game.start(dealer, deal);
        game
    }

    /// Threes, fours and threes, with a card to the kitty after each round.
    fn start(&mut self, dealer: Seat, deal: Vec<Card>) {
        debug_assert!(deal.len() == 43);
        self.hands = [Cards::EMPTY; 4];
        self.kitty = Cards::EMPTY;
        self.away = Cards::EMPTY;
        let mut cards = deal.iter().copied();
        for batch in [3, 4, 3] {
            for place in 1..=4 {
                let hand = &mut self.hands[(dealer + place) % 4];
                cards.by_ref().take(batch).for_each(|card| hand.add(card));
            }
            cards.by_ref().take(1).for_each(|card| self.kitty.add(card));
        }
        self.deal = deal;
        self.dealer = dealer;
        self.turn = left(dealer);
        self.phase = Phase::Auction;
        self.calls.clear();
        self.contract = None;
        self.table = None;
        self.actions.clear();
    }

    pub fn next_hand(&mut self, random: &mut Random) {
        if self.phase == Phase::Done && self.winner().is_none() {
            self.start(left(self.dealer), shuffled(random));
        }
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    pub fn turn(&self) -> Seat {
        self.turn
    }

    pub fn dealer(&self) -> Seat {
        self.dealer
    }

    pub fn deal(&self) -> &[Card] {
        &self.deal
    }

    pub fn actions(&self) -> &[Action] {
        &self.actions
    }

    pub fn records(&self) -> &[Record] {
        &self.records
    }

    pub fn misere_rule(&self) -> MisereRule {
        self.misere_rule
    }

    /// The side that has won the game: by making a contract that takes it to
    /// 500, or because the other side fell to minus 500. Points for tricks
    /// against a contract win nothing by themselves.
    pub fn winner(&self) -> Option<usize> {
        winner(&self.records)
    }

    pub fn view(&self, seat: Seat) -> View {
        let open = self.table.as_ref().and_then(|table| {
            let shown = table.contract.bid == Bid::OpenMisere && table.tricks_played() > 0;
            shown.then(|| self.hands[table.contract.by])
        });
        let mine = self.contract.is_some_and(|c| c.by == seat);
        View {
            seat,
            phase: self.phase,
            dealer: self.dealer,
            turn: self.turn,
            hand: self.hands[seat],
            away: if mine { self.away } else { Cards::EMPTY },
            calls: self.calls.clone(),
            contract: self.contract,
            table: self.table,
            open,
            scores: self.scores,
            misere_rule: self.misere_rule,
        }
    }

    /// Does what the player whose turn it is wants, or says why not.
    pub fn act(&mut self, action: Action) -> Result<(), String> {
        let seat = self.turn;
        match (self.phase, action) {
            (Phase::Auction, Action::Pass) => {
                self.calls.push((seat, Call::Pass));
                self.next_call();
            }
            (Phase::Auction, Action::Bid(bid)) => {
                let high = high(&self.calls).map(|c| c.bid);
                if !may_bid(bid, high, self.misere_rule) {
                    return Err(why_not(bid, high, self.misere_rule));
                }
                self.calls.push((seat, Call::Bid(bid)));
                self.next_call();
            }
            (Phase::Kitty, Action::Discard(cards)) => {
                if cards.len() != 3 || !cards.without(self.hands[seat]).is_empty() {
                    return Err("Choose three cards from your hand.".into());
                }
                self.away = cards;
                self.hands[seat] = self.hands[seat].without(cards);
                let choice = self.contract.is_some_and(|c| c.bid.trump().is_none())
                    && self.hands[seat].has(JOKER);
                self.phase = Phase::Joker;
                if !choice {
                    self.begin_play(None);
                }
            }
            (Phase::Joker, Action::Joker(suit)) => self.begin_play(suit),
            (Phase::Play, Action::Play(card, name)) => self.play(card, name)?,
            _ => return Err("Not now.".into()),
        }
        self.actions.push(action);
        Ok(())
    }

    fn next_call(&mut self) {
        let passed = |seat| self.calls.contains(&(seat, Call::Pass));
        let high = high(&self.calls);
        let bidding = (0..4).filter(|&seat| !passed(seat)).count();
        match high {
            None if bidding == 0 => {
                self.records.push(Record {
                    contract: None,
                    taken: 0,
                    points: [0; 2],
                    scores: self.scores,
                });
                self.phase = Phase::Done;
            }
            Some(contract) if bidding == 1 => {
                self.contract = Some(contract);
                self.turn = contract.by;
                self.hands[contract.by] = self.hands[contract.by].with(self.kitty);
                self.phase = Phase::Kitty;
            }
            _ => {
                let from = self.turn;
                let next = (1..=4).map(|n| (from + n) % 4).find(|&seat| !passed(seat));
                self.turn = next.unwrap_or(from);
            }
        }
    }

    fn begin_play(&mut self, joker_suit: Option<Suit>) {
        if let Some(contract) = self.contract {
            self.table = Some(Table::new(contract, joker_suit));
            self.turn = contract.by;
            self.phase = Phase::Play;
        }
    }

    fn play(&mut self, card: Card, name: Option<Suit>) -> Result<(), String> {
        let seat = self.turn;
        let Some(table) = &mut self.table else {
            return Err("Not now.".into());
        };
        let hand = self.hands[seat];
        if !hand.has(card) {
            return Err("That card is not in the hand.".into());
        }
        if !table.legal(hand).has(card) {
            return Err(why_not_play(table, hand, card));
        }
        if table.needs_name(card, hand) {
            match name {
                None => return Err("Name a suit for the joker.".into()),
                Some(suit) if table.led.has(suit) => {
                    return Err(format!("{} have been led already.", capital(suit.name())));
                }
                _ => {}
            }
        } else if name.is_some() {
            return Err("Only a joker that is led gets a suit.".into());
        }
        self.hands[seat].remove(card);
        table.play(card, name);
        self.turn = table.turn;
        if table.over() {
            let table = *table;
            self.score(&table);
        }
        Ok(())
    }

    fn score(&mut self, table: &Table) {
        let own = side(table.contract.by);
        let (made, others) = table.points();
        let mut points = [others; 2];
        points[own] = made;
        for (score, points) in self.scores.iter_mut().zip(points) {
            *score += points;
        }
        self.records.push(Record {
            contract: Some(table.contract),
            taken: table.side_taken(own),
            points,
            scores: self.scores,
        });
        self.phase = Phase::Done;
    }
}

pub fn winner(records: &[Record]) -> Option<usize> {
    let last = records.last()?;
    let own = side(last.contract?.by);
    if last.scores[own] >= GOAL && last.points[own] > 0 {
        Some(own)
    } else if last.scores[own] <= -GOAL {
        Some(1 - own)
    } else {
        None
    }
}

fn why_not(bid: Bid, high: Option<Bid>, rule: MisereRule) -> String {
    let too_low = high.is_some_and(|high| bid.height() <= high.height());
    match high {
        Some(high) if too_low => format!("That is not higher than {}.", high.words()),
        _ if rule == MisereRule::Never => "Misère is switched off in the settings.".into(),
        _ => "Misère needs a bid of seven just before it, by anybody.".into(),
    }
}

fn why_not_play(table: &Table, hand: Cards, card: Card) -> String {
    match table.trick.led {
        None => "All four suits have been led: keep the joker for the last trick.".into(),
        Some(led) if hand.keep(|c| table.suit(c) == Some(led)).is_empty() => {
            "In misère the joker must go when you cannot follow suit.".into()
        }
        Some(led) if table.free_joker(card) => {
            format!("You still have {}: the joker has to wait.", led.name())
        }
        Some(led) => {
            let bower = card.suit() == Some(led) && table.suit(card) != Some(led);
            if bower {
                format!("That jack is a trump now. Follow with {}.", led.name())
            } else {
                format!("Follow suit: you have {}.", led.name())
            }
        }
    }
}

pub fn capital(text: &str) -> String {
    let mut letters = text.chars();
    letters.next().map_or(String::new(), |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

pub fn shuffled(random: &mut Random) -> Vec<Card> {
    let mut cards: Vec<Card> = pack().iter().collect();
    random.shuffle(&mut cards);
    cards
}
