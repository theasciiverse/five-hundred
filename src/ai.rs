//! The computer players. They are given a `View`, which holds their own cards
//! and what everybody has seen, and nothing else: the hidden hands are not in
//! it. To choose, a player deals the cards it has not seen at random in ways
//! that fit what it knows, plays each deal to the end by simple habits, and
//! takes what does best on average.

use crate::cards::{ACE, Card, Cards, JACK, JOKER, Random, SUITS, Suit, pack};
use crate::rules::{
    Action, Bid, Call, Contract, Phase, SOUTH, Seat, Table, View, may_bid, partner, side, suit_in,
};

/// Imagined deals for a bid in each suit, and for a card.
const BID_DEALS: usize = 80;
const PLAY_DEALS: usize = 60;

/// What to do now, for the player whose turn it is.
pub fn choose(view: &View) -> Action {
    match view.phase {
        Phase::Auction => bid(view).0,
        Phase::Kitty => Action::Discard(discard(view.hand, trump(view), is_misere(view))),
        Phase::Joker => Action::Joker(joker_suit(view.hand, is_misere(view))),
        Phase::Play | Phase::Done => {
            let (card, name) = play(view);
            Action::Play(card, name)
        }
    }
}

fn trump(view: &View) -> Option<Suit> {
    view.contract.and_then(|c| c.bid.trump())
}

fn is_misere(view: &View) -> bool {
    view.contract.is_some_and(|c| c.bid.misere())
}

/// The same position always gives the same thoughts, so a hint stays the same.
fn random_for(view: &View) -> Random {
    let mut seed = view.hand.bits() ^ (view.seat as u64) << 60;
    if let Some(table) = &view.table {
        seed ^= table.played.bits().rotate_left(17);
    }
    Random::new(seed)
}

// ---- Imagined deals ----

/// Hands the others may have, dealt from the cards this seat has not seen.
fn imagine(view: &View, random: &mut Random) -> [Cards; 4] {
    let mut best = [Cards::EMPTY; 4];
    let mut most = i32::MIN;
    // Deals that explain the bidding are likelier.
    for _ in 0..4 {
        let hands = deal(view, random);
        let sense = sense(view, &hands);
        if sense > most {
            (best, most) = (hands, sense);
        }
    }
    best
}

fn deal(view: &View, random: &mut Random) -> [Cards; 4] {
    let mut hands = [Cards::EMPTY; 4];
    hands[view.seat] = view.hand;
    let mut unseen = pack().without(view.hand).without(view.away);
    let mut room = [10usize; 4];
    if let Some(table) = &view.table {
        unseen = unseen.without(table.played);
        room = std::array::from_fn(|seat| table.count(seat));
        if let Some(open) = view.open {
            hands[table.contract.by] = open;
            unseen = unseen.without(open);
        }
    }
    let may_have = |seat: Seat, card: Card| {
        view.table.as_ref().is_none_or(|table| {
            let has_suit = table.suit(card).is_none_or(|s| !table.voids[seat].has(s));
            has_suit && !(table.free_joker(card) && table.no_joker[seat])
        })
    };
    let mut cards: Vec<Card> = unseen.iter().collect();
    let wanted: usize = (0..4).map(|seat| room[seat] - hands[seat].len()).sum();
    // Unseen cards that are in nobody's hand: the kitty, or what was put away.
    let nobody = cards.len().saturating_sub(wanted);
    // What does not fit goes to the cards out of play; strictness ends when
    // chance leaves no other way.
    for _ in 0..12 {
        let mut trial = hands;
        random.shuffle(&mut cards);
        // The cards that fewest players can have find their place first.
        cards.sort_by_key(|&card| (0..4).filter(|&seat| may_have(seat, card)).count());
        let mut spare = Cards::EMPTY;
        for &card in &cards {
            let free = |seat: Seat| room[seat] - trial[seat].len().min(room[seat]);
            let fits = |seat: Seat| if may_have(seat, card) { free(seat) } else { 0 };
            let out = nobody - spare.len();
            let total: usize = (0..4).map(fits).sum::<usize>() + out;
            if total == 0 {
                break;
            }
            let mut pick = random.below(total);
            let seat = (0..4).find(|&seat| {
                let here = fits(seat);
                let found = pick < here;
                if !found {
                    pick -= here;
                }
                found
            });
            match seat {
                Some(seat) => trial[seat].add(card),
                None => spare.add(card),
            }
        }
        if (0..4).all(|seat| trial[seat].len() == room[seat]) {
            return trial;
        }
    }
    let mut rest = cards.into_iter();
    for seat in 0..4 {
        while hands[seat].len() < room[seat] {
            match rest.next() {
                Some(card) => hands[seat].add(card),
                None => break,
            }
        }
    }
    hands
}

/// How well a deal explains the bids: who bids a suit has some of it.
fn sense(view: &View, hands: &[Cards; 4]) -> i32 {
    let mut sum = 0;
    for &(seat, call) in &view.calls {
        let Call::Bid(Bid::Tricks(_, trump)) = call else {
            continue;
        };
        if seat == view.seat {
            continue;
        }
        let good = |card: Card| match trump {
            Some(_) => suit_in(card, trump, None) == trump,
            None => card.rank() >= ACE - 1,
        };
        let count = hands[seat].keep(good).len();
        sum += count.min(6) as i32 * 2 + i32::from(hands[seat].has(JOKER));
    }
    sum
}

/// Plays a deal to the end by habit.
fn finish(mut table: Table, hands: &mut [Cards; 4]) -> Table {
    while !table.over() {
        let seat = table.turn;
        let hand = hands[seat];
        let card = habit(&table, seat, hand);
        let name = table
            .needs_name(card, hand)
            .then(|| best_name(&table, hand));
        hands[seat].remove(card);
        table.play(card, name);
    }
    table
}

// ---- Bidding ----

/// What a hand may do in one suit.
#[derive(Clone, Copy, Debug)]
pub struct Outlook {
    pub trump: Option<Suit>,
    /// How many of the imagined deals gave at least so many tricks.
    at_least: [usize; 11],
    pub average: f64,
}

impl Outlook {
    fn chance(&self, tricks: u8) -> f64 {
        (self.at_least[tricks as usize] as f64 + 0.5) / (BID_DEALS as f64 + 1.0)
    }
}

/// Plays the hand as contractor, kitty and all, in many imagined deals.
fn outlook(view: &View, bid: Bid, random: &mut Random) -> Outlook {
    let mut at_least = [0; 11];
    let mut sum = 0;
    let known = pack().without(view.hand);
    for _ in 0..BID_DEALS {
        let mut hands = imagine(view, random);
        let kitty = hands.iter().fold(known, |rest, &hand| rest.without(hand));
        let me = view.seat;
        let hand = hands[me].with(kitty);
        hands[me] = hand.without(discard(hand, bid.trump(), bid.misere()));
        let joker = (bid.trump().is_none() && hands[me].has(JOKER))
            .then(|| joker_suit(hands[me], bid.misere()))
            .flatten();
        let table = finish(Table::new(Contract { bid, by: me }, joker), &mut hands);
        let taken = table.side_taken(side(me)) as usize;
        sum += taken;
        at_least[..=taken].iter_mut().for_each(|n| *n += 1);
    }
    Outlook {
        trump: bid.trump(),
        at_least,
        average: sum as f64 / BID_DEALS as f64,
    }
}

/// The call and, for the hint, what it rests on.
pub fn bid(view: &View) -> (Action, Option<Outlook>) {
    let mut random = random_for(view);
    let high = view.calls.iter().rev().find_map(|&(by, call)| match call {
        Call::Bid(bid) => Some((by, bid)),
        Call::Pass => None,
    });
    // Points a bid is worth on average, the tricks of the others counted. A
    // little less than even, as real opponents lead better than habit does.
    let gain = |chance: f64, value: f64| (chance - 0.04) * value - (1.04 - chance) * value;
    let mut found: Option<(f64, Bid, Outlook)> = None;
    let mut consider = |worth: f64, bid: Bid, outlook: Outlook| {
        if found.is_none_or(|(most, ..)| worth > most) {
            found = Some((worth, bid, outlook));
        }
    };
    let trumps = SUITS.into_iter().map(Some).chain([None]);
    for trump in trumps {
        let seen = outlook(view, Bid::Tricks(7, trump), &mut random);
        for tricks in 6..=10 {
            let bid = Bid::Tricks(tricks, trump);
            if view.may_bid(bid) {
                let value = f64::from(bid.value());
                consider(gain(seen.chance(tricks), value), bid, seen);
            }
        }
    }
    for bid in [Bid::Misere, Bid::OpenMisere] {
        if view.may_bid(bid) && looks_low(view.hand) {
            let seen = outlook(view, bid, &mut random);
            // Habit defends misère badly, and worse against an open hand.
            let lost = seen.at_least[1] as f64 / BID_DEALS as f64;
            let care = if bid == Bid::OpenMisere { 3.0 } else { 1.6 };
            let chance = (0.97 - lost * care).max(0.0);
            consider(gain(chance, f64::from(bid.value())), bid, seen);
        }
    }
    // A partner's bid is worth something as it stands.
    let enough = match high {
        Some((by, bid)) if by == partner(view.seat) => 20.0 + 0.45 * f64::from(bid.value()),
        _ => 12.0,
    };
    match found {
        Some((worth, bid, outlook)) if worth > enough => (Action::Bid(bid), Some(outlook)),
        Some((_, _, outlook)) => (Action::Pass, Some(outlook)),
        None => (Action::Pass, None),
    }
}

/// A hand worth thinking about misère with: every suit has a low card.
fn looks_low(hand: Cards) -> bool {
    SUITS.iter().all(|&suit| {
        let cards = hand.keep(|card| card.suit() == Some(suit));
        cards
            .iter()
            .map(Card::rank)
            .min()
            .is_none_or(|low| low <= 8)
    })
}

// ---- The kitty and the joker ----

/// The three cards to put away.
pub fn discard(hand: Cards, trump: Option<Suit>, misere: bool) -> Cards {
    let mut left = hand;
    let mut away = Cards::EMPTY;
    for _ in 0..3 {
        let worst = left.iter().max_by_key(|&card| {
            if misere {
                danger(left, card)
            } else {
                -keep_worth(left, card, trump)
            }
        });
        if let Some(card) = worst {
            left.remove(card);
            away.add(card);
        }
    }
    away
}

/// How much a card may hurt in misère: high cards without low ones below.
fn danger(hand: Cards, card: Card) -> i32 {
    let Some(suit) = card.suit() else {
        return 1000;
    };
    let below = hand.keep(|c| c.suit() == Some(suit) && c < card).len() as i32;
    let low = i32::from(card.rank()) - 5;
    low * 10 - below * 14
}

fn keep_worth(hand: Cards, card: Card, trump: Option<Suit>) -> i32 {
    let Some(suit) = suit_in(card, trump, None) else {
        return 1000;
    };
    let rank = i32::from(card.rank());
    if Some(suit) == trump {
        return 500 + rank;
    }
    let held = hand.keep(|c| suit_in(c, trump, None) == Some(suit));
    let count = held.len() as i32;
    if card.rank() == ACE {
        return 300;
    }
    let above = held.keep(|c| c > card).len() as i32;
    if trump.is_none() {
        // Long suits win tricks here, and high cards need company.
        return rank * 6 + count * 12;
    }
    match card.rank() {
        13 if count >= 2 => 200,
        12 if count >= 3 => 90,
        // Being rid of a short suit is worth a trump later.
        _ => rank + count * 10 + above * 5,
    }
}

/// Which suit to give the contractor's joker in a hand without trumps.
fn joker_suit(hand: Cards, misere: bool) -> Option<Suit> {
    let count = |suit: Suit| hand.keep(|c| c.suit() == Some(suit)).len();
    if misere {
        // A suit without cards, or the one it can hide in best.
        let low = |suit: Suit| hand.keep(|c| c.suit() == Some(suit) && c.rank() < 9).len();
        return SUITS
            .into_iter()
            .max_by_key(|&suit| if count(suit) == 0 { 99 } else { low(suit) });
    }
    // Free, it stops any suit.
    None
}

// ---- Playing a card ----

/// The card to play, and the suit asked for with a joker.
pub fn play(view: &View) -> (Card, Option<Suit>) {
    let Some(table) = &view.table else {
        return (JOKER, None);
    };
    let legal = table.legal(view.hand);
    let first = habit(table, view.seat, view.hand);
    let name = |card| {
        table
            .needs_name(card, view.hand)
            .then(|| best_name(table, view.hand))
    };
    if legal.len() < 2 {
        return (first, name(first));
    }
    let mut random = random_for(view);
    let choices: Vec<Card> = legal.iter().collect();
    let mut sums = vec![0.0; choices.len()];
    let me = side(view.seat);
    for _ in 0..PLAY_DEALS {
        let deal = imagine(view, &mut random);
        for (&card, sum) in choices.iter().zip(&mut sums) {
            let mut hands = deal;
            let mut table = *table;
            hands[view.seat].remove(card);
            table.play(card, name(card));
            let end = finish(table, &mut hands);
            let (own, others) = end.points();
            let good =
                f64::from(own - others) + 4.0 * f64::from(end.side_taken(side(end.contract.by)));
            *sum += if side(end.contract.by) == me {
                good
            } else {
                -good
            };
        }
    }
    // Habit wins unless another card is clearly better.
    let margin = f64::from(table.contract.bid.value()) * 0.03 * PLAY_DEALS as f64;
    let mut best = (first, f64::MIN);
    for (&card, &sum) in choices.iter().zip(&sums) {
        let sum = if card == first { sum + margin } else { sum };
        if sum > best.1 {
            best = (card, sum);
        }
    }
    (best.0, name(best.0))
}

/// A suit to ask for with a joker: a long one of one's own that is still new.
fn best_name(table: &Table, hand: Cards) -> Suit {
    let misere = table.contract.bid.misere();
    let count = |suit: Suit| hand.keep(|c| c.suit() == Some(suit)).len();
    SUITS
        .into_iter()
        .filter(|&suit| !table.led.has(suit))
        .max_by_key(|&suit| {
            if misere {
                10 - count(suit)
            } else {
                count(suit)
            }
        })
        .unwrap_or(Suit::Spades)
}

/// Whether no card that is still out can beat this one in its own suit.
pub fn is_boss(table: &Table, hand: Cards, card: Card) -> bool {
    let led = table.suit(card);
    let mine = table.power(card, led);
    let out = pack().without(table.played).without(hand);
    !out.iter().any(|other| {
        (table.suit(other) == led || table.free_joker(other)) && table.power(other, led) > mine
    })
}

/// Trumps that neither this hand nor the table has shown.
pub fn trumps_out(table: &Table, hand: Cards) -> usize {
    let Some(trump) = table.trump() else {
        return 0;
    };
    let out = pack().without(table.played).without(hand);
    out.keep(|card| table.suit(card) == Some(trump)).len()
}

/// A quick, plain choice of card from one's own hand and the table.
fn habit(table: &Table, seat: Seat, hand: Cards) -> Card {
    let legal = table.legal(hand);
    if legal.len() == 1 {
        return first_of(legal);
    }
    if table.contract.bid.misere() {
        misere_habit(table, seat, hand, legal)
    } else if table.trick.is_empty() {
        lead_habit(table, seat, hand, legal)
    } else {
        follow_habit(table, seat, hand, legal)
    }
}

fn first_of(cards: Cards) -> Card {
    cards.iter().next().unwrap_or(JOKER)
}

/// How gladly a card is given away when it cannot win: low is glad.
fn cost(table: &Table, hand: Cards, card: Card) -> i32 {
    if table.free_joker(card) {
        return 1000;
    }
    let suit = table.suit(card);
    if suit == table.trump() {
        return 200 + i32::from(table.power(card, suit));
    }
    let count = hand.keep(|c| table.suit(c) == suit).len() as i32;
    let rank = i32::from(card.rank());
    let guard = match card.rank() {
        ACE => 60,
        13 if count <= 2 => 30,
        _ => 0,
    };
    rank * 3
        + guard
        + if table.trump().is_some() {
            count * 2
        } else {
            0
        }
}

fn cheapest(table: &Table, hand: Cards, cards: Cards) -> Card {
    cards
        .iter()
        .min_by_key(|&card| cost(table, hand, card))
        .unwrap_or(JOKER)
}

fn lead_habit(table: &Table, seat: Seat, hand: Cards, legal: Cards) -> Card {
    let attack = side(seat) == side(table.contract.by);
    let trump = table.trump();
    let trumps = legal.keep(|card| trump.is_some() && table.suit(card) == trump);
    let bosses = legal.keep(|card| is_boss(table, hand, card));
    let out = trumps_out(table, hand);
    if attack && out > 0 {
        let strong = trumps.keep(|card| bosses.has(card));
        if let Some(card) = strong.iter().max_by_key(|&c| table.power(c, trump)) {
            return card;
        }
        // Low trumps draw the higher ones while there are enough.
        if seat == table.contract.by && trumps.len() >= 4 {
            return cheapest(table, hand, trumps);
        }
    }
    let plain = bosses.without(trumps).keep(|c| !table.free_joker(c));
    // The shortest suit first: its ace is trumped last.
    let short = |card: Card| hand.keep(|c| table.suit(c) == table.suit(card)).len();
    let ace = if trump.is_some() {
        plain.iter().min_by_key(|&card| short(card))
    } else {
        plain.iter().max_by_key(|&card| short(card))
    };
    if let Some(card) = ace {
        return card;
    }
    if attack && out == 0 && !trumps.is_empty() && trumps.len() == hand.len() {
        return first_of(trumps);
    }
    let others = legal.without(trumps).keep(|c| !table.free_joker(c));
    if others.is_empty() {
        return if trumps.is_empty() {
            first_of(legal)
        } else {
            cheapest(table, hand, trumps)
        };
    }
    // A low card: from a short suit with trumps, from a long one without.
    others
        .iter()
        .min_by_key(|&card| {
            let count = short(card) as i32;
            let length = if trump.is_some() { count } else { -count };
            length * 6 + i32::from(card.rank())
        })
        .unwrap_or(JOKER)
}

fn follow_habit(table: &Table, seat: Seat, hand: Cards, legal: Cards) -> Card {
    let led = table.trick.led;
    let Some((by, best)) = table.winning() else {
        return first_of(legal);
    };
    let last = table.trick.len() + 1 == table.players();
    let power = |card: Card| table.power(card, led);
    let winners = legal.keep(|card| power(card) > power(best));
    let low = cheapest(table, hand, legal);
    if winners.is_empty() {
        return low;
    }
    let safe = |card: Card| last || is_boss(table, hand, card);
    if by == partner(seat) && (safe(best) || power(best) >= 13 && table.trick.len() == 2) {
        return low;
    }
    let least = winners.iter().min_by_key(|&card| power(card));
    if last {
        return least.unwrap_or(low);
    }
    let boss = winners.keep(safe).iter().min_by_key(|&card| power(card));
    let trumping = |card: Card| table.trump().is_some() && table.suit(card) == table.trump();
    match least {
        // A small trump on a side suit is enough.
        Some(card) if trumping(card) && led != table.trump() => card,
        _ => match boss {
            Some(card) if !table.free_joker(card) || by != partner(seat) => card,
            // Third hand plays high; second hand waits.
            _ if table.trick.len() == 2 && by != partner(seat) => winners
                .iter()
                .max_by_key(|&card| power(card))
                .unwrap_or(low),
            _ => low,
        },
    }
}

fn misere_habit(table: &Table, seat: Seat, hand: Cards, legal: Cards) -> Card {
    let led = table.trick.led;
    let alone = table.contract.by;
    let highest = |cards: Cards| cards.iter().max_by_key(|card| card.rank());
    let lowest = |cards: Cards| cards.iter().min_by_key(|card| card.rank());
    if table.trick.is_empty() {
        let known = legal.keep(|c| !table.free_joker(c));
        let known = if known.is_empty() { legal } else { known };
        // Lead what the lone player must follow, and low.
        let useful = known.keep(|c| {
            seat == alone
                || table
                    .suit(c)
                    .is_none_or(|suit| !table.voids[alone].has(suit))
        });
        let pool = if useful.is_empty() { known } else { useful };
        return lowest(pool).unwrap_or(JOKER);
    }
    let Some((by, best)) = table.winning() else {
        return first_of(legal);
    };
    let power = |card: Card| table.power(card, led);
    let under = legal.keep(|card| power(card) < power(best));
    if seat == alone {
        if legal.iter().any(|card| table.suit(card) != led) {
            // Free to throw: away with the most dangerous one.
            return legal
                .iter()
                .max_by_key(|&card| danger(hand, card))
                .unwrap_or(JOKER);
        }
        return highest(under).or(lowest(legal)).unwrap_or(JOKER);
    }
    if table.trick.by(alone).is_none() {
        // The lone player is still to come: stay low.
        return lowest(legal).unwrap_or(JOKER);
    }
    if by == alone && !under.is_empty() {
        return highest(under).unwrap_or(JOKER);
    }
    highest(legal).unwrap_or(JOKER)
}

// ---- Hints ----

/// What the computer would do in the player's place, and one line of reason.
pub fn hint(view: &View) -> (Action, String) {
    match view.phase {
        Phase::Auction => {
            let (action, outlook) = bid(view);
            let reason = bid_reason(view, action, outlook);
            (action, reason)
        }
        Phase::Kitty => {
            let action = choose(view);
            let reason = if is_misere(view) {
                "Put away the cards most likely to win a trick."
            } else if trump(view).is_some() {
                "Keep trumps, aces and guarded kings; run out of a weak suit."
            } else {
                "Keep aces, high cards and your longest suit."
            };
            (action, reason.into())
        }
        Phase::Joker => {
            let action = choose(view);
            let reason = match action {
                Action::Joker(Some(suit)) => {
                    format!("In {} the joker is easiest to lose.", suit.name())
                }
                _ => "Without a suit it can stop any suit you run out of.".into(),
            };
            (action, reason)
        }
        Phase::Play | Phase::Done => {
            let (card, name) = play(view);
            (Action::Play(card, name), play_reason(view, card))
        }
    }
}

fn bid_reason(view: &View, action: Action, outlook: Option<Outlook>) -> String {
    let Some(outlook) = outlook else {
        return "There is no higher bid left to make.".into();
    };
    let trump = outlook.trump;
    let about = outlook.average.round();
    match action {
        Action::Bid(bid) if bid.misere() => "Your low cards should duck under every trick.".into(),
        Action::Bid(Bid::Tricks(..)) => match trump {
            Some(suit) => {
                let cards = view.hand.keep(|c| suit_in(c, trump, None) == trump);
                let bowers = cards.keep(|c| c.rank() == JACK).len();
                let tops = [
                    cards.has(JOKER).then_some("the joker"),
                    [None, Some("a bower"), Some("both bowers")][bowers],
                ];
                let tops: Vec<&str> = tops.into_iter().flatten().collect();
                let with: String = tops.iter().map(|top| format!(", {top}")).collect();
                let n = cards.len();
                let name = suit.name();
                format!("{n} {name}{with}: about {about} tricks with North.")
            }
            None => format!("High cards all round: about {about} tricks with North."),
        },
        _ => {
            let partner_leads = view
                .calls
                .iter()
                .rev()
                .find(|c| c.1 != Call::Pass)
                .is_some_and(|c| c.0 == partner(view.seat));
            if partner_leads {
                "Partner has the bid, and your hand does not promise more.".into()
            } else if may_bid(
                Bid::Tricks(6, Some(Suit::Spades)),
                view.high(),
                view.misere_rule,
            ) {
                "Too few sure tricks for a bid of six. Let the others risk it.".into()
            } else {
                "Going higher would risk more than your cards promise.".into()
            }
        }
    }
}

fn play_reason(view: &View, card: Card) -> String {
    let Some(table) = &view.table else {
        return String::new();
    };
    let hand = view.hand;
    let legal = table.legal(hand);
    let misere = table.contract.bid.misere();
    let alone = table.contract.by == view.seat;
    let led = table.trick.led;
    let trump = table.trump();
    let is_trump = trump.is_some() && table.suit(card) == trump;
    let text = if legal.len() == 1 {
        "It is the only card you may play."
    } else if misere && table.trick.is_empty() {
        if alone {
            "A low lead: somebody should have to beat it."
        } else {
            "A low lead is hard to duck under."
        }
    } else if misere && alone {
        match table.winning() {
            Some((_, best)) if table.power(card, led) > table.power(best, led) => {
                "Nothing goes under this trick, so hope for a higher card."
            }
            _ if table.suit(card) != led => {
                "You cannot follow: throw away your most dangerous card."
            }
            _ => "The highest card that still stays under the trick.",
        }
    } else if misere {
        "Keep the lone player from getting under you."
    } else if table.trick.is_empty() {
        if is_trump && side(view.seat) == side(table.contract.by) {
            "Draw the other side's trumps before they can use them."
        } else if table.free_joker(card) {
            "Nothing beats the joker, and you choose the suit."
        } else if is_boss(table, hand, card) {
            "No card of its suit that is still out can beat it."
        } else {
            "No sure winner to lead: a low card risks little."
        }
    } else {
        let (by, best) = table.winning().unwrap_or((SOUTH, card));
        let last = table.trick.len() + 1 == table.players();
        if table.power(card, led) > table.power(best, led) {
            if is_trump && led != trump {
                "You are out of the suit that was led, so a trump can win it."
            } else if last {
                "You play last, and this is enough to win."
            } else if is_boss(table, hand, card) {
                "It wins now: no higher card of the suit is out."
            } else {
                "It takes the lead and makes the others play high."
            }
        } else if by == partner(view.seat) {
            "Partner is winning, so save your good cards."
        } else if legal
            .iter()
            .all(|c| table.power(c, led) < table.power(best, led))
        {
            "You cannot win this trick, so give up your least useful card."
        } else {
            "Not worth a high card yet: leave it to partner."
        }
    };
    text.into()
}
