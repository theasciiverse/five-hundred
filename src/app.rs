//! The game at the table: whose turn it is, what the keys do, and how long
//! things take. What is drawn is in `screen`.

use std::time::{Duration, Instant};

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use log::{debug, info, warn};

use crate::ai;
use crate::cards::{Card, Cards, JACK, JOKER, Random, SUITS, Suit};
use crate::help;
use crate::rules::{
    Action, Bid, Match, NORTH, Phase, SEAT_NAMES, SOUTH, Seat, View, capital, side, suit_in,
};
use crate::save::{self, Pace, Settings};
use crate::screen::Layout;
use crate::sound::{Noise, Sound};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Menu,
    Table,
    Settings,
    Help(usize),
}

/// What happens on the table while nobody may act.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stage {
    /// It is the player's turn.
    Yours,
    Deal,
    /// A computer player thinks.
    Think,
    /// A card is on its way to the middle, from this place on the screen.
    Fly {
        seat: Seat,
        card: Card,
        from: (i32, i32),
    },
    /// A complete trick lies there.
    Rest,
    Gather,
    /// The hand is scored.
    Result,
}

/// The menu's lines.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    Resume,
    New,
    Help,
    Settings,
    Quit,
}

/// A line of the bid table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Line {
    Tricks(u8),
    Misere,
    OpenMisere,
    Pass,
}

pub const LINES: [Line; 8] = [
    Line::Tricks(6),
    Line::Tricks(7),
    Line::Misere,
    Line::Tricks(8),
    Line::Tricks(9),
    Line::Tricks(10),
    Line::OpenMisere,
    Line::Pass,
];
pub const PASS_LINE: usize = 7;

/// The question which suit the joker gets.
#[derive(Clone, Debug)]
pub struct Ask {
    pub options: Vec<Option<Suit>>,
    pub at: usize,
    /// The joker is being led; otherwise the contractor names it beforehand.
    pub lead: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Hint,
    Wrong,
}

pub const KEYS: [char; 13] = [
    '1', '2', '3', '4', '5', '6', '7', '8', '9', '0', 'a', 'b', 'c',
];

pub struct App {
    pub page: Page,
    back: Page,
    pub settings: Settings,
    pub game: Option<Match>,
    random: Random,
    pub stage: Stage,
    since: Instant,
    pub item: usize,
    sure: bool,
    pub setting: usize,
    /// The chosen card in the hand, counted from the left.
    pub card: usize,
    /// The cards marked to be put away.
    pub marked: Cards,
    pub fresh: Cards,
    pub bid: (usize, usize),
    pub ask: Option<Ask>,
    pub show_last: bool,
    pub note: Option<(String, Tone)>,
    pub news: String,
    pub size: (u16, u16),
    pub scroll: usize,
    sound: Option<Sound>,
    pub muted: bool,
    pub quit: bool,
}

impl App {
    pub fn new(settings: Settings, seed: u64, sound: Option<Sound>, muted: bool) -> Self {
        let muted = muted || !settings.sound || sound.is_none();
        Self {
            page: Page::Menu,
            back: Page::Menu,
            settings,
            game: save::load_game(),
            random: Random::new(seed),
            stage: Stage::Think,
            since: Instant::now(),
            item: 0,
            sure: false,
            setting: 0,
            card: 0,
            marked: Cards::EMPTY,
            fresh: Cards::EMPTY,
            bid: (PASS_LINE, 0),
            ask: None,
            show_last: false,
            note: None,
            news: String::new(),
            size: (80, 24),
            scroll: 0,
            sound,
            muted,
            quit: false,
        }
    }

    pub fn has_sound(&self) -> bool {
        self.sound.is_some()
    }

    fn noise(&self, noise: Noise) {
        if let Some(sound) = &self.sound
            && !self.muted
        {
            debug!("sound {noise:?}");
            sound.play(noise);
        }
    }

    // ---- Time ----

    /// Seconds a computer player takes.
    fn beat(&self) -> f32 {
        [1.3, 0.7, 0.28, 0.0][self.settings.pace as usize]
    }

    /// How long the stage lasts; none when it waits for a key.
    fn length(&self) -> Option<f32> {
        let beat = self.beat();
        let slow = |view: Phase| if view == Phase::Auction { 1.2 } else { 1.0 };
        match self.stage {
            Stage::Yours | Stage::Result => None,
            Stage::Rest if self.settings.wait => None,
            Stage::Deal => Some(beat.min(0.7) * 1.4),
            Stage::Think => Some(match self.game.as_ref().map(Match::phase) {
                Some(Phase::Kitty | Phase::Joker) => beat * 2.2,
                Some(phase) => beat * slow(phase),
                None => 0.0,
            }),
            Stage::Fly { .. } => Some((beat * 0.4).min(0.4)),
            Stage::Rest => Some(beat * 1.9),
            Stage::Gather => Some((beat * 0.45).min(0.4)),
        }
    }

    /// How far the stage is, 0 to 1.
    pub fn progress(&self) -> f32 {
        match self.length() {
            Some(length) if length > 0.0 => (self.since.elapsed().as_secs_f32() / length).min(1.0),
            _ => 1.0,
        }
    }

    /// When the screen next needs a look.
    pub fn next_look(&self) -> Duration {
        let moving = matches!(self.stage, Stage::Deal | Stage::Fly { .. } | Stage::Gather);
        match self.length() {
            Some(_) if self.page == Page::Table && moving => Duration::from_millis(25),
            Some(length) if self.page == Page::Table => Duration::from_secs_f32(length)
                .saturating_sub(self.since.elapsed())
                .max(Duration::from_millis(1)),
            _ => Duration::from_secs(1),
        }
    }

    fn enter(&mut self, stage: Stage) {
        debug!("stage {stage:?}");
        self.stage = stage;
        self.since = Instant::now();
    }

    /// Lets time pass; true when something changed.
    pub fn tick(&mut self) -> bool {
        if self.page != Page::Table {
            return false;
        }
        let mut changed = false;
        // At the instant pace much may happen between two looks.
        while let Some(length) = self.length() {
            if self.since.elapsed().as_secs_f32() < length {
                break;
            }
            self.finish_stage();
            changed = true;
        }
        changed || matches!(self.stage, Stage::Deal | Stage::Fly { .. } | Stage::Gather)
    }

    fn finish_stage(&mut self) {
        match self.stage {
            Stage::Think => self.computer(),
            Stage::Fly { .. } if self.trick_complete() => {
                if let Some(winner) = self.view().and_then(|v| v.table?.last).map(|last| last.1) {
                    self.noise(Noise::Trick(side(winner) == 0));
                    let verb = if winner == SOUTH { "win" } else { "wins" };
                    self.news = format!("{} {verb} the trick.", SEAT_NAMES[winner]);
                }
                self.enter(Stage::Rest);
            }
            Stage::Rest => self.enter(Stage::Gather),
            Stage::Yours | Stage::Result => {}
            Stage::Deal | Stage::Fly { .. } | Stage::Gather => self.go_on(),
        }
    }

    fn trick_complete(&self) -> bool {
        self.view()
            .and_then(|view| view.table)
            .is_some_and(|table| table.trick.is_empty() && table.last.is_some())
    }

    pub fn view(&self) -> Option<View> {
        self.game.as_ref().map(|game| game.view(SOUTH))
    }

    /// Finds out who is next.
    fn go_on(&mut self) {
        let Some(game) = &self.game else { return };
        let (phase, turn) = (game.phase(), game.turn());
        if phase == Phase::Done {
            if let Some(record) = game.records().last() {
                let good = record.points[0] > record.points[1];
                let noise = match game.winner() {
                    Some(0) => Noise::Win,
                    _ => Noise::Score(good),
                };
                info!("hand over: {record:?}, winner {:?}", game.winner());
                self.noise(noise);
            }
            self.enter(Stage::Result);
        } else if turn == SOUTH {
            self.enter(Stage::Yours);
            self.prepare();
        } else {
            self.enter(Stage::Think);
        }
    }

    /// Puts the cursor where the player's turn begins.
    fn prepare(&mut self) {
        let Some(view) = self.view() else { return };
        self.marked = Cards::EMPTY;
        self.ask = None;
        match view.phase {
            Phase::Auction => self.bid = (PASS_LINE, self.bid.1),
            Phase::Kitty => self.card = 0,
            Phase::Joker => {
                let options = [None].into_iter().chain(SUITS.map(Some)).collect();
                self.ask = Some(Ask {
                    options,
                    at: 0,
                    lead: false,
                });
            }
            _ => {
                let legal = view.legal();
                let cards = self.sorted(&view);
                self.card = self.card.min(cards.len().saturating_sub(1));
                if !cards.get(self.card).is_some_and(|&card| legal.has(card)) {
                    self.card = cards.iter().position(|&c| legal.has(c)).unwrap_or(0);
                }
            }
        }
    }

    // ---- Doing things ----

    fn computer(&mut self) {
        let Some(game) = &self.game else { return };
        let turn = game.turn();
        if game.phase() == Phase::Done || turn == SOUTH {
            self.go_on();
            return;
        }
        // Only what this seat may know goes to its player.
        let action = ai::choose(&game.view(turn));
        if let Err(error) = self.act(action) {
            warn!("computer player {turn} did {action:?}: {error}");
        }
    }

    fn act(&mut self, action: Action) -> Result<(), String> {
        let from = self.leaves_from(action);
        let before = self.view().map(|view| view.hand);
        let Some(game) = &mut self.game else {
            return Ok(());
        };
        let seat = game.turn();
        game.act(action)?;
        info!("{} {action:?}", SEAT_NAMES[seat]);
        if let Err(error) = save::save_game(game) {
            warn!("the game was not saved: {error}");
        }
        self.note = None;
        self.show_last = false;
        self.ask = None;
        self.marked = Cards::EMPTY;
        self.tell(seat, action);
        if let Some(view) = self.view() {
            self.fresh = match (view.phase, before) {
                (Phase::Kitty, Some(before)) => view.hand.without(before),
                _ => Cards::EMPTY,
            };
        }
        if let Action::Play(card, _) = action {
            self.noise(Noise::Card);
            self.enter(Stage::Fly { seat, card, from });
        } else {
            self.go_on();
        }
        Ok(())
    }

    /// Where on the screen a card that is played comes from.
    fn leaves_from(&self, action: Action) -> (i32, i32) {
        let (Some(view), Action::Play(card, _)) = (self.view(), action) else {
            return (0, 0);
        };
        let layout = Layout::new(self.size);
        if view.turn != SOUTH {
            return layout.seat_corner(view.turn);
        }
        let cards = self.sorted(&view);
        let at = cards.iter().position(|&c| c == card).unwrap_or(0);
        (layout.hand_x(cards.len(), at), layout.hand_y)
    }

    fn tell(&mut self, seat: Seat, action: Action) {
        let who = SEAT_NAMES[seat];
        let s = if seat == SOUTH { "" } else { "s" };
        let es = if seat == SOUTH { "" } else { "es" };
        self.news = match action {
            Action::Pass => format!("{who} pass{es}."),
            Action::Bid(bid) => format!("{who} bid{s} {}.", bid.words()),
            Action::Discard(_) => format!("{who} put{s} three cards away."),
            Action::Joker(Some(suit)) => {
                format!("{who} make{s} the joker one of the {}.", suit.name())
            }
            Action::Joker(None) => format!("{who} keep{s} the joker free."),
            Action::Play(card, Some(suit)) => {
                format!("{who} lead{s} the {card} and ask{s} for {}.", suit.name())
            }
            Action::Play(card, None) => format!("{who} play{s} {card}."),
        };
    }

    fn new_game(&mut self) {
        let dealer = self.random.below(4);
        let game = Match::new(dealer, self.settings.misere, &mut self.random);
        info!("new game, dealer {}", SEAT_NAMES[dealer]);
        self.game = Some(game);
        self.start_hand();
    }

    fn start_hand(&mut self) {
        if let Some(game) = &self.game {
            if let Err(error) = save::save_game(game) {
                warn!("the game was not saved: {error}");
            }
            let s = if game.dealer() == SOUTH { "" } else { "s" };
            self.news = format!("{} deal{s}.", SEAT_NAMES[game.dealer()]);
        }
        self.note = None;
        self.ask = None;
        self.show_last = false;
        self.marked = Cards::EMPTY;
        self.fresh = Cards::EMPTY;
        self.page = Page::Table;
        self.noise(Noise::Card);
        self.enter(Stage::Deal);
    }

    // ---- What the screen asks ----

    pub fn items(&self) -> Vec<Item> {
        let mut items = vec![Item::New, Item::Help, Item::Settings, Item::Quit];
        if self.going_on() {
            items.insert(0, Item::Resume);
        }
        items
    }

    fn going_on(&self) -> bool {
        self.game
            .as_ref()
            .is_some_and(|game| game.winner().is_none())
    }

    /// The trumps to sort the hand by: the contract's.
    pub fn trump(view: &View) -> Option<Suit> {
        view.contract.and_then(|c| c.bid.trump())
    }

    /// The player's cards from left to right: trumps first, colors alternating.
    pub fn sorted(&self, view: &View) -> Vec<Card> {
        let trump = Self::trump(view);
        let joker = view.table.and_then(|table| table.joker_suit);
        let has = |suit| {
            let mut suits = view.hand.iter().map(|c| suit_in(c, trump, joker));
            suits.any(|s| s == Some(suit))
        };
        // Red and black take turns; the color with more suits begins.
        let mut rest: Vec<Suit> = SUITS.into_iter().filter(|&suit| has(suit)).collect();
        let reds = rest.iter().filter(|suit| suit.red()).count();
        let mut red = reds * 2 > rest.len();
        let mut order = Vec::new();
        if let Some(trump) = trump {
            rest.retain(|&suit| suit != trump);
            order.push(trump);
            red = !trump.red();
        }
        while !rest.is_empty() {
            let at = rest.iter().position(|suit| suit.red() == red).unwrap_or(0);
            red = !rest[at].red();
            order.push(rest.remove(at));
        }
        let mut cards: Vec<Card> = view.hand.iter().collect();
        cards.sort_by_key(|&card| {
            let suit = suit_in(card, trump, joker);
            let place = suit.map_or(0, |s| 1 + order.iter().position(|&o| o == s).unwrap_or(0));
            let bower = trump.is_some() && suit == trump && card.rank() == JACK;
            let height = match card {
                JOKER => 40,
                _ if bower => 30 + u8::from(card.suit() == trump),
                _ => card.rank(),
            };
            (place, std::cmp::Reverse(height))
        });
        cards
    }

    /// The bid under the cursor; none on the pass line.
    pub fn bid_at(&self) -> Option<Bid> {
        match LINES[self.bid.0] {
            Line::Tricks(n) => Some(Bid::Tricks(n, SUITS.get(self.bid.1).copied())),
            Line::Misere => Some(Bid::Misere),
            Line::OpenMisere => Some(Bid::OpenMisere),
            Line::Pass => None,
        }
    }

    pub fn your_turn(&self, phase: Phase) -> bool {
        self.stage == Stage::Yours && self.game.as_ref().is_some_and(|g| g.phase() == phase)
    }

    // ---- Keys ----

    pub fn key(&mut self, key: KeyEvent) {
        if key.modifiers.contains(KeyModifiers::CONTROL) {
            if key.code == KeyCode::Char('c') {
                self.quit = true;
            }
            return;
        }
        let code = match key.code {
            KeyCode::Char(c) => KeyCode::Char(c.to_ascii_lowercase()),
            code => code,
        };
        match code {
            KeyCode::Char('m') => return self.toggle_sound(),
            KeyCode::Char('?') if !matches!(self.page, Page::Help(_)) => {
                return self.open(Page::Help(0));
            }
            _ => {}
        }
        match self.page {
            Page::Menu => self.menu_key(code),
            Page::Table => self.table_key(code),
            Page::Settings => self.settings_key(code),
            Page::Help(page) => self.help_key(code, page),
        }
    }

    fn open(&mut self, page: Page) {
        self.back = self.page;
        self.scroll = 0;
        self.page = page;
    }

    fn toggle_sound(&mut self) {
        if self.has_sound() {
            self.muted = !self.muted;
            self.settings.sound = !self.muted;
            self.keep_settings();
        }
    }

    fn keep_settings(&self) {
        if let Err(error) = self.settings.save() {
            warn!("the settings were not saved: {error}");
        }
    }

    fn menu_key(&mut self, code: KeyCode) {
        let items = self.items();
        self.item = self.item.min(items.len() - 1);
        match code {
            KeyCode::Up | KeyCode::Char('k') => {
                self.item = (self.item + items.len() - 1) % items.len();
            }
            KeyCode::Down | KeyCode::Char('j') => self.item = (self.item + 1) % items.len(),
            KeyCode::Enter | KeyCode::Char(' ') => match items[self.item] {
                Item::Resume => {
                    self.page = Page::Table;
                    self.note = None;
                    self.go_on();
                }
                Item::New if self.going_on() && !self.sure => {
                    self.sure = true;
                    let text = "This gives up the game in progress. Enter again to deal.";
                    self.note = Some((text.into(), Tone::Wrong));
                    return;
                }
                Item::New => self.new_game(),
                Item::Help => self.open(Page::Help(0)),
                Item::Settings => self.open(Page::Settings),
                Item::Quit => self.quit = true,
            },
            KeyCode::Char('q') | KeyCode::Esc => self.quit = true,
            _ => {}
        }
        if self.sure {
            self.sure = false;
            self.note = None;
        }
    }

    fn settings_key(&mut self, code: KeyCode) {
        const COUNT: usize = 5;
        match code {
            KeyCode::Up | KeyCode::Char('k') => self.setting = (self.setting + COUNT - 1) % COUNT,
            KeyCode::Down | KeyCode::Char('j') => self.setting = (self.setting + 1) % COUNT,
            KeyCode::Enter | KeyCode::Char(' ') | KeyCode::Right | KeyCode::Left => {
                match self.setting {
                    0 => self.settings.pace = self.settings.pace.next(),
                    1 => self.settings.wait = !self.settings.wait,
                    2 => self.settings.four_colors = !self.settings.four_colors,
                    3 => return self.toggle_sound(),
                    _ => self.settings.misere = save::next_misere(self.settings.misere),
                }
                self.keep_settings();
            }
            KeyCode::Esc | KeyCode::Char('q') => self.page = self.back,
            _ => {}
        }
    }

    fn help_key(&mut self, code: KeyCode, page: usize) {
        let count = help::PAGES.len();
        let turn = |page| Page::Help(page % count);
        match code {
            KeyCode::Right | KeyCode::Enter | KeyCode::Char(' ') | KeyCode::Tab => {
                (self.page, self.scroll) = (turn(page + 1), 0);
            }
            KeyCode::Left | KeyCode::BackTab => {
                (self.page, self.scroll) = (turn(page + count - 1), 0);
            }
            KeyCode::Down => self.scroll += 1,
            KeyCode::Up => self.scroll = self.scroll.saturating_sub(1),
            KeyCode::Esc | KeyCode::Char('q' | '?') => self.page = self.back,
            KeyCode::Char(c @ '1'..='9') => {
                let page = c as usize - '1' as usize;
                if page < count {
                    (self.page, self.scroll) = (Page::Help(page), 0);
                }
            }
            _ => {}
        }
    }

    fn table_key(&mut self, code: KeyCode) {
        let enter = matches!(code, KeyCode::Enter | KeyCode::Char(' '));
        match code {
            KeyCode::Char('q') | KeyCode::Esc => {
                if self.show_last {
                    self.show_last = false;
                } else if self.ask.as_ref().is_some_and(|ask| ask.lead) {
                    self.ask = None;
                } else {
                    self.page = Page::Menu;
                    self.item = 0;
                    self.note = None;
                }
                return;
            }
            KeyCode::Char('f') => {
                self.settings.pace = self.settings.pace.next();
                self.keep_settings();
                return;
            }
            KeyCode::Char('t') => {
                let any = self.view().and_then(|v| v.table?.last).is_some();
                self.show_last = any && !self.show_last && self.stage == Stage::Yours;
                return;
            }
            _ => {}
        }
        self.show_last = false;
        match self.stage {
            Stage::Yours => {
                // An Enter that was meant to hurry the others must not play.
                if enter && self.since.elapsed() < Duration::from_millis(180) {
                    return;
                }
                self.your_key(code);
            }
            Stage::Result => {
                if enter {
                    self.after_result();
                }
            }
            _ if enter => self.finish_stage(),
            _ => {}
        }
    }

    fn after_result(&mut self) {
        let Some(game) = &mut self.game else { return };
        if game.winner().is_some() {
            self.game = None;
            self.page = Page::Menu;
            self.item = 0;
        } else {
            game.next_hand(&mut self.random);
            self.start_hand();
        }
    }

    fn your_key(&mut self, code: KeyCode) {
        let Some(view) = self.view() else { return };
        if code == KeyCode::Char('h') {
            return self.hint(&view);
        }
        if self.ask.is_some() {
            return self.ask_key(code, &view);
        }
        match view.phase {
            Phase::Auction => self.bid_key(code),
            Phase::Kitty => self.kitty_key(code, &view),
            _ => self.play_key(code, &view),
        }
    }

    fn try_act(&mut self, action: Action) {
        if let Err(why) = self.act(action) {
            info!("refused: {why}");
            self.note = Some((why, Tone::Wrong));
        }
    }

    fn bid_key(&mut self, code: KeyCode) {
        let (line, column) = self.bid;
        let count = LINES.len();
        match code {
            KeyCode::Up => self.bid.0 = (line + count - 1) % count,
            KeyCode::Down => self.bid.0 = (line + 1) % count,
            KeyCode::Left => self.bid.1 = (column + 4) % 5,
            KeyCode::Right => self.bid.1 = (column + 1) % 5,
            KeyCode::Char(c @ ('6'..='9' | '0')) => {
                let tricks = if c == '0' { 10 } else { c as u8 - b'0' };
                let at = LINES.iter().position(|&l| l == Line::Tricks(tricks));
                self.bid.0 = at.unwrap_or(line);
            }
            KeyCode::Char('p') => return self.try_act(Action::Pass),
            KeyCode::Enter | KeyCode::Char(' ') => {
                return self.try_act(self.bid_at().map_or(Action::Pass, Action::Bid));
            }
            _ => return,
        }
        self.note = None;
    }

    fn kitty_key(&mut self, code: KeyCode, view: &View) {
        let cards = self.sorted(view);
        let count = cards.len();
        match code {
            KeyCode::Left => self.card = (self.card + count - 1) % count,
            KeyCode::Right => self.card = (self.card + 1) % count,
            KeyCode::Enter if self.marked.len() == 3 => {
                self.try_act(Action::Discard(self.marked));
            }
            KeyCode::Enter | KeyCode::Char(' ') | KeyCode::Up | KeyCode::Down => {
                self.mark(cards[self.card.min(count - 1)]);
            }
            KeyCode::Char(c) => {
                let Some(at) = KEYS.iter().position(|&k| k == c).filter(|&at| at < count) else {
                    return;
                };
                self.card = at;
                self.mark(cards[at]);
            }
            _ => {}
        }
    }

    fn mark(&mut self, card: Card) {
        self.note = None;
        if self.marked.has(card) {
            self.marked.remove(card);
        } else if self.marked.len() < 3 {
            self.marked.add(card);
        } else {
            let text = "Three are chosen. Take one back first, or press Enter.";
            self.note = Some((text.into(), Tone::Wrong));
        }
    }

    fn play_key(&mut self, code: KeyCode, view: &View) {
        let cards = self.sorted(view);
        let legal = view.legal();
        let count = cards.len();
        if count == 0 {
            return;
        }
        let step = |from: usize, by: usize| {
            let mut places = (1..=count).map(|n| (from + n * by) % count);
            places.find(|&at| legal.has(cards[at])).unwrap_or(from)
        };
        match code {
            KeyCode::Left => self.card = step(self.card, count - 1),
            KeyCode::Right => self.card = step(self.card, 1),
            KeyCode::Enter | KeyCode::Char(' ') | KeyCode::Up => {
                self.lay(cards[self.card.min(count - 1)], view);
            }
            KeyCode::Char(c) => {
                if let Some(at) = KEYS.iter().position(|&k| k == c).filter(|&at| at < count) {
                    if legal.has(cards[at]) {
                        self.card = at;
                    }
                    self.lay(cards[at], view);
                }
            }
            _ => {}
        }
    }

    fn lay(&mut self, card: Card, view: &View) {
        if let Some(table) = view.table
            && table.legal(view.hand).has(card)
            && table.needs_name(card, view.hand)
        {
            let new = SUITS.into_iter().filter(|&suit| !table.led.has(suit));
            self.ask = Some(Ask {
                options: new.map(Some).collect(),
                at: 0,
                lead: true,
            });
            return;
        }
        self.try_act(Action::Play(card, None));
    }

    fn ask_key(&mut self, code: KeyCode, _view: &View) {
        let Some(ask) = &mut self.ask else { return };
        let count = ask.options.len();
        let mut choice = None;
        match code {
            KeyCode::Left | KeyCode::Up => ask.at = (ask.at + count - 1) % count,
            KeyCode::Right | KeyCode::Down => ask.at = (ask.at + 1) % count,
            KeyCode::Enter | KeyCode::Char(' ') => choice = Some(ask.at),
            KeyCode::Char(c @ '1'..='5') => choice = Some(c as usize - '1' as usize),
            _ => {}
        }
        let lead = ask.lead;
        if let Some(&suit) = choice.and_then(|at| ask.options.get(at)) {
            self.try_act(if lead {
                Action::Play(JOKER, suit)
            } else {
                Action::Joker(suit)
            });
        }
    }

    /// Puts the cursor on what the computer would do, and says why.
    fn hint(&mut self, view: &View) {
        let (action, reason) = ai::hint(view);
        let what = match action {
            Action::Pass => {
                self.bid.0 = PASS_LINE;
                "Pass".to_string()
            }
            Action::Bid(bid) => {
                let line = match bid {
                    Bid::Tricks(n, _) => Line::Tricks(n),
                    Bid::Misere => Line::Misere,
                    Bid::OpenMisere => Line::OpenMisere,
                };
                self.bid.0 = LINES.iter().position(|&l| l == line).unwrap_or(PASS_LINE);
                if let Bid::Tricks(_, suit) = bid {
                    self.bid.1 = suit.map_or(4, |s| s as usize);
                }
                bid.to_string()
            }
            Action::Discard(cards) => {
                self.marked = cards;
                let names: Vec<String> = cards.iter().map(|c| c.to_string()).collect();
                names.join(" ")
            }
            Action::Joker(suit) => {
                if let Some(ask) = &mut self.ask {
                    ask.at = ask.options.iter().position(|&o| o == suit).unwrap_or(0);
                }
                capital(suit.map_or("no suit", Suit::name))
            }
            Action::Play(card, name) => {
                let cards = self.sorted(view);
                self.card = cards.iter().position(|&c| c == card).unwrap_or(self.card);
                match (&mut self.ask, name) {
                    (Some(ask), Some(_)) => {
                        ask.at = ask.options.iter().position(|&o| o == name).unwrap_or(0);
                    }
                    (ask, _) => *ask = None,
                }
                match name {
                    Some(suit) => format!("{card} for {}", suit.name()),
                    None => card.to_string(),
                }
            }
        };
        self.note = Some((format!("{what}. {reason}"), Tone::Hint));
    }

    /// One line about everything, for the log.
    pub fn log(&self) {
        let view = self.view();
        debug!(
            "state: page {:?} stage {:?} pace {} muted {} phase {:?} hand {:?} card {} bid {:?} \
             scores {:?} taken {:?}",
            self.page,
            self.stage,
            self.settings.pace.name(),
            self.muted,
            view.as_ref().map(|v| v.phase),
            view.as_ref().map(|v| v.hand),
            self.card,
            self.bid_at(),
            view.as_ref().map(|v| v.scores),
            view.as_ref().and_then(|v| v.table).map(|t| t.taken),
        );
    }

    /// Whether the partner has put the cards down, or the player has.
    pub fn sits_out(view: &View, seat: Seat) -> bool {
        view.table.and_then(|table| table.sits_out()) == Some(seat)
            || view
                .contract
                .is_some_and(|c| c.bid.misere() && c.by == NORTH && seat == SOUTH)
    }
}

/// The pace set on the command line.
pub fn pace(text: &str) -> Option<Pace> {
    Pace::ALL.into_iter().find(|pace| pace.name() == text)
}
