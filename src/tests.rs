//! Tests of the rules, each named after the rule it checks.

use crate::ai;
use crate::cards::*;
use crate::rules::*;

use Suit::{Clubs, Diamonds, Hearts, Spades};

/// "J♥ 10♠ Joker" as cards.
pub fn cards(text: &str) -> Vec<Card> {
    text.split_whitespace()
        .map(|word| {
            pack()
                .iter()
                .find(|card| card.to_string() == word)
                .unwrap_or_else(|| panic!("no card {word}"))
        })
        .collect()
}

fn card(text: &str) -> Card {
    cards(text)[0]
}

fn set(text: &str) -> Cards {
    cards(text).into_iter().collect()
}

fn table(bid: Bid, joker: Option<Suit>) -> Table {
    Table::new(Contract { bid, by: SOUTH }, joker)
}

/// A pack that gives south, west, north and these cards; east and the kitty
/// get the rest. East deals, so south has the first word.
fn deal(hands: [&str; 4]) -> Vec<Card> {
    let mut rest = pack();
    let mut hands = hands.map(|text| {
        let hand = cards(text);
        hand.iter().for_each(|&card| rest.remove(card));
        hand
    });
    let mut rest = rest.iter();
    for hand in &mut hands {
        while hand.len() < 10 {
            hand.push(rest.next().unwrap());
        }
    }
    let kitty: Vec<Card> = rest.collect();
    let mut out = Vec::new();
    let mut from = 0;
    for (round, batch) in [3, 4, 3].into_iter().enumerate() {
        for hand in &hands {
            out.extend(&hand[from..from + batch]);
        }
        out.push(kitty[round]);
        from += batch;
    }
    out
}

const EAST: Seat = 3;
const WEST: Seat = 1;

fn game(hands: [&str; 4]) -> Match {
    Match::with(EAST, MisereRule::default(), Vec::new(), deal(hands))
}

fn bid(tricks: u8, suit: Suit) -> Bid {
    Bid::Tricks(tricks, Some(suit))
}

const NT7: Bid = Bid::Tricks(7, None);

#[test]
fn the_pack_has_43_cards() {
    assert_eq!(pack().len(), 43);
    let count = |suit| pack().keep(|c| c.suit() == Some(suit)).len();
    assert_eq!(
        [Spades, Clubs, Diamonds, Hearts].map(count),
        [10, 10, 11, 11]
    );
    assert!(pack().has(JOKER) && pack().has(card("4♥")));
    assert!(!pack().iter().any(|c| c.to_string() == "4♠"));
}

#[test]
fn ten_cards_each_and_three_in_the_kitty() {
    let mut random = Random::new(5);
    let game = Match::new(NORTH, MisereRule::default(), &mut random);
    let mut seen = Cards::EMPTY;
    for seat in 0..4 {
        let hand = game.view(seat).hand;
        assert_eq!(hand.len(), 10);
        assert_eq!(seen.without(hand), seen);
        seen = seen.with(hand);
    }
    assert_eq!(pack().without(seen).len(), 3);
    assert_eq!(game.turn(), EAST, "the player to the dealer's left begins");
}

#[test]
fn values_and_order_of_the_bids() {
    let values = |n| {
        [
            Some(Spades),
            Some(Clubs),
            Some(Diamonds),
            Some(Hearts),
            None,
        ]
        .map(|s| Bid::Tricks(n, s).value())
    };
    assert_eq!(values(6), [40, 60, 80, 100, 120]);
    assert_eq!(values(7), [140, 160, 180, 200, 220]);
    assert_eq!(values(8), [240, 260, 280, 300, 320]);
    assert_eq!(values(9), [340, 360, 380, 400, 420]);
    assert_eq!(values(10), [440, 460, 480, 500, 520]);
    assert_eq!((Bid::Misere.value(), Bid::OpenMisere.value()), (250, 500));
    let all: Vec<String> = Bid::all().map(|b| b.to_string()).collect();
    let place = |name: &str| all.iter().position(|b| b == name).unwrap();
    assert_eq!(all.len(), 27);
    assert_eq!(place("Misère"), place("7NT") + 1);
    assert_eq!(place("Misère") + 1, place("8♠"));
    assert_eq!(place("Open mis."), place("10♦") + 1);
    assert_eq!(place("Open mis.") + 1, place("10♥"));
}

#[test]
fn misere_only_over_a_seven() {
    let rule = MisereRule::AfterSeven;
    assert!(!may_bid(Bid::Misere, None, rule));
    assert!(!may_bid(Bid::Misere, Some(bid(6, Hearts)), rule));
    assert!(may_bid(Bid::Misere, Some(bid(7, Spades)), rule));
    assert!(may_bid(Bid::Misere, Some(NT7), rule));
    assert!(!may_bid(Bid::Misere, Some(bid(8, Spades)), rule));
    assert!(may_bid(bid(8, Spades), Some(Bid::Misere), rule));
    assert!(!may_bid(NT7, Some(Bid::Misere), rule));
    assert!(may_bid(Bid::OpenMisere, None, rule));
    assert!(may_bid(Bid::OpenMisere, Some(bid(10, Diamonds)), rule));
    assert!(!may_bid(Bid::OpenMisere, Some(bid(10, Hearts)), rule));
    assert!(may_bid(Bid::Misere, None, MisereRule::AnyTime));
    assert!(!may_bid(Bid::OpenMisere, None, MisereRule::Never));
}

#[test]
fn a_pass_is_final_and_the_last_bidder_gets_the_kitty() {
    let mut game = game(["", "", "", ""]);
    game.act(Action::Bid(bid(6, Spades))).unwrap();
    game.act(Action::Pass).unwrap();
    assert!(game.act(Action::Bid(bid(6, Spades))).is_err());
    game.act(Action::Bid(bid(6, Clubs))).unwrap();
    game.act(Action::Pass).unwrap();
    game.act(Action::Bid(bid(7, Spades))).unwrap();
    assert_eq!(game.turn(), NORTH, "west has passed and is not asked again");
    game.act(Action::Pass).unwrap();
    let view = game.view(SOUTH);
    assert_eq!(
        (view.phase, view.turn, view.hand.len()),
        (Phase::Kitty, SOUTH, 13)
    );
    assert_eq!(
        view.contract,
        Some(Contract {
            bid: bid(7, Spades),
            by: SOUTH
        })
    );
    assert!(game.act(Action::Discard(set("4♥"))).is_err());
    let away: Cards = view.hand.iter().take(3).collect();
    game.act(Action::Discard(away)).unwrap();
    assert_eq!(game.view(SOUTH).away, away);
    assert_eq!(game.view(WEST).away, Cards::EMPTY, "nobody else knows them");
    assert_eq!(game.view(SOUTH).turn, SOUTH, "the contractor leads");
}

#[test]
fn three_passes_leave_the_fourth_a_choice_and_four_throw_the_hand_in() {
    let mut random = Random::new(1);
    let mut game = Match::new(EAST, MisereRule::default(), &mut random);
    for _ in 0..3 {
        game.act(Action::Pass).unwrap();
    }
    assert_eq!((game.phase(), game.turn()), (Phase::Auction, EAST));
    game.act(Action::Pass).unwrap();
    assert_eq!(game.phase(), Phase::Done);
    assert_eq!(game.records()[0].points, [0, 0]);
    game.next_hand(&mut random);
    assert_eq!(
        (game.dealer(), game.turn()),
        (SOUTH, WEST),
        "the deal moves on"
    );
}

#[test]
fn joker_and_bowers_on_top_of_the_trumps() {
    for trump in SUITS {
        let table = table(bid(7, trump), None);
        let mut order: Vec<Card> = pack()
            .iter()
            .filter(|&c| table.suit(c) == Some(trump))
            .collect();
        order.sort_by_key(|&c| std::cmp::Reverse(table.power(c, Some(trump))));
        let top = [
            JOKER,
            Card::new(trump, JACK),
            Card::new(trump.sister(), JACK),
            Card::new(trump, ACE),
            Card::new(trump, 13),
            Card::new(trump, 12),
            Card::new(trump, 10),
        ];
        assert_eq!(order[..7], top);
        assert_eq!(order.len(), if trump.red() { 13 } else { 12 });
    }
    let plain = table(NT7, None);
    assert_eq!(plain.suit(card("J♦")), Some(Diamonds));
    assert!(plain.power(card("Q♦"), Some(Diamonds)) > plain.power(card("J♦"), Some(Diamonds)));
}

#[test]
fn the_left_bower_follows_as_a_trump() {
    let mut table = table(bid(7, Hearts), None);
    table.play(card("5♦"), None);
    let hand = set("J♦ 9♠ 6♥");
    assert_eq!(
        table.legal(hand),
        hand,
        "J♦ is no diamond now, so all may go"
    );
    assert_eq!(table.legal(set("J♦ 7♦ 9♠")), set("7♦"));
    let mut table = self::table(bid(7, Hearts), None);
    table.play(card("A♥"), None);
    assert_eq!(table.legal(set("J♦ 7♦ 9♠")), set("J♦"));
    assert_eq!(table.legal(set("Joker 7♦ 9♠")), set("Joker"));
    table.play(card("J♦"), None);
    table.play(card("Q♥"), None);
    assert!(table.play(card("K♥"), None));
    assert_eq!(table.taken, [0, 1, 0, 0]);
}

#[test]
fn a_free_joker_waits_until_the_suit_has_run_out() {
    let mut table = table(NT7, None);
    table.play(card("A♠"), None);
    assert_eq!(table.legal(set("Joker 5♠ 7♦")), set("5♠"));
    // Without spades it may go, but need not.
    assert_eq!(table.legal(set("Joker 7♦")), set("Joker 7♦"));
    table.play(JOKER, None);
    table.play(card("K♠"), None);
    table.play(card("Q♠"), None);
    assert_eq!(table.taken, [0, 1, 0, 0], "the joker wins any trick");
    let mut table = self::table(Bid::Misere, None);
    table.play(card("A♠"), None);
    assert_eq!(
        table.legal(set("Joker 7♦")),
        set("Joker"),
        "in misère it must"
    );
}

#[test]
fn a_joker_that_is_led_names_a_new_suit() {
    let mut game = game([
        "Joker A♠ K♠ Q♠ J♠ A♣ K♣ Q♣ A♥ K♥",
        "10♠ 9♠",
        "8♠ 7♠",
        "6♠ 5♠",
    ]);
    game.act(Action::Bid(NT7)).unwrap();
    for _ in 0..3 {
        game.act(Action::Pass).unwrap();
    }
    let kitty = game
        .view(SOUTH)
        .hand
        .without(set("Joker A♠ K♠ Q♠ J♠ A♣ K♣ Q♣ A♥ K♥"));
    game.act(Action::Discard(kitty)).unwrap();
    assert_eq!(game.phase(), Phase::Joker);
    game.act(Action::Joker(None)).unwrap();
    assert!(game.act(Action::Play(JOKER, None)).is_err());
    assert!(game.act(Action::Play(card("A♠"), Some(Hearts))).is_err());
    game.act(Action::Play(JOKER, Some(Spades))).unwrap();
    assert_eq!(
        game.view(WEST).legal(),
        set("10♠ 9♠"),
        "they must follow it"
    );
    for card in ["9♠", "7♠", "5♠"] {
        game.act(Action::Play(cards(card)[0], None)).unwrap();
    }
    assert_eq!(game.view(SOUTH).table.unwrap().taken, [1, 0, 0, 0]);
}

#[test]
fn a_joker_cannot_name_a_suit_that_was_led_nor_lead_after_all_four() {
    let mut table = table(NT7, None);
    let played = |table: &mut Table, text: &str| {
        cards(text).iter().for_each(|&c| {
            table.play(c, None);
        });
    };
    played(&mut table, "A♠ 5♠ 6♠ 7♠ A♣ 5♣ 6♣ 7♣ A♦ 5♦ 6♦ 7♦");
    assert!(table.legal(set("Joker 9♠")).has(JOKER));
    played(&mut table, "A♥ 5♥ 6♥ 7♥");
    assert_eq!(table.legal(set("Joker 9♠")), set("9♠"));
    assert_eq!(
        table.legal(set("Joker")),
        set("Joker"),
        "but to the last trick"
    );
    assert!(!table.needs_name(JOKER, set("Joker")));
    table.play(JOKER, None);
    assert_eq!(table.legal(set("9♠")), set("9♠"));
    table.play(card("9♠"), None);
    table.play(card("10♠"), None);
    table.play(card("K♥"), None);
    assert_eq!(table.taken[SOUTH], 5);
}

#[test]
fn a_joker_given_a_suit_is_its_highest_card_and_no_more() {
    let mut table = table(Bid::Misere, Some(Hearts));
    assert_eq!(table.suit(JOKER), Some(Hearts));
    table.play(card("5♣"), None);
    assert_eq!(table.turn, WEST);
    table.play(card("9♣"), None);
    assert_eq!(table.turn, EAST, "north sits out");
    assert!(table.play(card("K♣"), None));
    table.play(card("A♣"), None);
    assert_eq!(table.legal(set("Joker 4♥")), set("Joker 4♥"));
    table.play(JOKER, None);
    table.play(card("10♣"), None);
    assert_eq!(table.taken, [0, 0, 0, 2], "thrown on clubs it wins nothing");
    let mut table = self::table(Bid::Tricks(7, None), Some(Hearts));
    table.play(card("A♥"), None);
    assert_eq!(
        table.legal(set("Joker 9♠")),
        set("Joker"),
        "it follows hearts"
    );
}

/// A finished hand in which south and north took so many tricks.
fn finished(bid: Bid, taken: u8) -> Table {
    let mut table = table(bid, None);
    table.taken = [taken, 10 - taken, 0, 0];
    table
}

#[test]
fn scoring_of_a_hand() {
    let points = |bid, taken| finished(bid, taken).points();
    assert_eq!(points(bid(7, Hearts), 7), (200, 30));
    assert_eq!(
        points(bid(7, Hearts), 9),
        (200, 10),
        "nothing for more tricks"
    );
    assert_eq!(points(bid(7, Hearts), 6), (-200, 40));
    assert_eq!(
        points(bid(6, Spades), 10),
        (250, 0),
        "a slam pays at least 250"
    );
    assert_eq!(points(bid(8, Spades), 10), (250, 0));
    assert_eq!(points(bid(8, Clubs), 10), (260, 0));
    assert_eq!(points(bid(10, Spades), 9), (-440, 10));
    assert_eq!(points(Bid::Misere, 0), (250, 0));
    assert_eq!(points(Bid::Misere, 1), (-250, 0));
    assert_eq!(points(Bid::OpenMisere, 0), (500, 0));
    assert_eq!(points(Bid::OpenMisere, 1), (-500, 0));
}

#[test]
fn only_a_contract_wins_and_minus_500_loses() {
    let record = |by, points: [i32; 2], scores| {
        [Record {
            contract: Some(Contract {
                bid: bid(7, Spades),
                by,
            }),
            taken: 7,
            points,
            scores,
        }]
    };
    assert_eq!(winner(&record(SOUTH, [140, 30], [500, 300])), Some(0));
    assert_eq!(winner(&record(SOUTH, [140, 30], [490, 510])), None);
    assert_eq!(winner(&record(SOUTH, [-140, 40], [510, 540])), None);
    assert_eq!(winner(&record(WEST, [30, 140], [520, 510])), Some(1));
    assert_eq!(winner(&record(WEST, [40, -140], [0, -500])), Some(0));
    assert_eq!(winner(&record(WEST, [40, -140], [0, -490])), None);
}

#[test]
fn misere_is_played_alone_and_ends_with_a_trick() {
    let mut game = game(["A♠ A♣ A♦ A♥ K♠ K♣ K♦ K♥ Q♠ Q♣", "", "", ""]);
    for action in [Action::Bid(NT7), Action::Bid(Bid::Misere)] {
        game.act(action).unwrap();
    }
    for _ in 0..3 {
        game.act(Action::Pass).unwrap();
    }
    let view = game.view(WEST);
    assert_eq!(view.contract.unwrap().by, WEST);
    let mut steps = 0;
    while game.phase() != Phase::Done {
        assert_ne!(
            (game.phase(), game.turn()),
            (Phase::Play, EAST),
            "east sits out"
        );
        game.act(ai::choose(&game.view(game.turn()))).unwrap();
        steps += 1;
        assert!(steps < 40);
    }
    let record = game.records()[0];
    assert_eq!(record.points[0], 0);
    assert_eq!(record.points[1].abs(), 250);
}

#[test]
fn an_open_misere_is_shown_after_the_first_trick() {
    let mut game = game(["", "", "", ""]);
    game.act(Action::Bid(Bid::OpenMisere)).unwrap();
    for _ in 0..3 {
        game.act(Action::Pass).unwrap();
    }
    while game.phase() != Phase::Done {
        let shown = game.view(WEST).open;
        let table = game.view(WEST).table;
        let after = table.is_some_and(|t| t.tricks_played() > 0);
        assert_eq!(shown.is_some(), after);
        if let Some(cards) = shown {
            assert_eq!(cards, game.view(SOUTH).hand);
        }
        game.act(ai::choose(&game.view(game.turn()))).unwrap();
    }
}

#[test]
fn hints_are_moves_that_fit_on_a_line() {
    let mut random = Random::new(21);
    let mut game = Match::new(EAST, MisereRule::default(), &mut random);
    for _ in 0..12 {
        while game.phase() != Phase::Done {
            let view = game.view(game.turn());
            let (action, reason) = ai::hint(&view);
            assert_eq!(action, ai::choose(&view), "the same as it plays itself");
            // "Hint: Joker for diamonds. " and the line of 78.
            assert!(
                !reason.is_empty() && reason.chars().count() <= 62,
                "{reason}"
            );
            game.act(action).unwrap();
        }
        if game.winner().is_some() {
            game = Match::new(EAST, MisereRule::default(), &mut random);
        } else {
            game.next_hand(&mut random);
        }
    }
}

/// Other hidden hands must not change what a player does.
#[test]
fn players_do_not_peek() {
    let south = "A♥ K♥ Q♥ J♥ 9♠ 8♠ 7♣ 6♣ 5♦ 4♦";
    let one = game([south, "A♠ A♣", "", "Joker"]);
    let other = game([south, "Joker", "A♠ A♣", ""]);
    assert_eq!(ai::choose(&one.view(SOUTH)), ai::choose(&other.view(SOUTH)));
    assert_ne!(one.view(WEST).hand, other.view(WEST).hand);
}

/// Plays whole games with four computer players; every card must be legal and
/// the contracts must be made about as often as people make them.
#[test]
fn computers_keep_to_the_rules_and_bid_what_they_can_make() {
    let (mut hands, mut bids, mut made, mut passed) = (0, 0, 0, 0);
    let mut kinds = std::collections::BTreeMap::new();
    for seed in 0..30 {
        let mut random = Random::new(seed);
        let mut game = Match::new(seed as usize % 4, MisereRule::default(), &mut random);
        while hands < 400 {
            while game.phase() != Phase::Done {
                let view = game.view(game.turn());
                game.act(ai::choose(&view)).unwrap();
            }
            let record = *game.records().last().unwrap();
            hands += 1;
            match record.contract {
                None => passed += 1,
                Some(contract) => {
                    let good = record.points[side(contract.by)] > 0;
                    bids += 1;
                    made += usize::from(good);
                    let entry = kinds.entry(contract.bid.height()).or_insert((
                        contract.bid.to_string(),
                        0,
                        0,
                    ));
                    entry.1 += 1;
                    entry.2 += usize::from(good);
                }
            }
            if game.winner().is_some() || game.records().len() > 60 {
                break;
            }
            game.next_hand(&mut random);
        }
    }
    println!("{hands} hands, {passed} passed out, {made} of {bids} made\n{kinds:?}");
    assert!(
        made * 100 > bids * 50 && made * 100 < bids * 90,
        "{made} of {bids}"
    );
    assert!(passed * 3 < hands);
}
