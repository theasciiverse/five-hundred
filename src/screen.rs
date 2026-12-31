//! What the player sees, drawn from `App` and the view from the south seat.

use ratatui::buffer::Buffer;

use crate::app::{App, Item, KEYS, LINES, Line, Page, Stage, Tone};
use crate::art::Size;
use crate::cards::{Card, Cards, SUITS, Suit};
use crate::help;
use crate::paint::{Colors, GOLD, INK, Paint, Pose, Rgb, SOFT, WARM, length};
use crate::rules::{
    Bid, Call, MisereRule, NORTH, Phase, SEAT_NAMES, SOUTH, Seat, Table, Trick, View, left,
    partner, side, suit_in,
};
use crate::save;

pub const SMALLEST: (u16, u16) = (80, 24);

/// Where things are in a window of this size.
#[derive(Clone, Copy, Debug)]
pub struct Layout {
    pub size: Size,
    cols: i32,
    rows: i32,
    /// Width of the table, left of the score sheet.
    table: i32,
    /// First row of the trick, which takes two cards and a line.
    trick: i32,
    /// The player's own line above the hand.
    own: i32,
    pub hand_y: i32,
}

impl Layout {
    pub fn new((cols, rows): (u16, u16)) -> Self {
        let (cols, rows) = (i32::from(cols), i32::from(rows));
        let fits = |size: &Size| {
            let wide = match size {
                Size::Small | Size::Medium => 80,
                Size::Large => 96,
                Size::Huge => 126,
            };
            rows >= 3 * size.height() + 9 && cols >= wide
        };
        let size = Size::ALL
            .into_iter()
            .rev()
            .find(fits)
            .unwrap_or(Size::Small);
        let high = size.height();
        let spare = (rows - (3 * high + 9)).max(0);
        let hand_y = rows - 3 - high - (spare / 4).min(2);
        let own = hand_y - 2 - (spare / 6).min(1);
        let sheet = if cols >= 100 { 28 } else { 22 };
        let room = own - 3;
        Self {
            size,
            cols,
            rows,
            table: cols - sheet,
            trick: 3 + (room - (2 * high + 1)) / 2,
            own,
            hand_y,
        }
    }

    fn middle(&self) -> i32 {
        self.table / 2
    }

    /// Upper left corner of a seat's card in the trick.
    fn spot(&self, seat: Seat) -> (i32, i32) {
        let (w, h) = (self.size.width(), self.size.height());
        let x = self.middle() - w / 2;
        let gap = 1 + (self.table - 3 * w - 24).clamp(0, 6) / 2;
        match seat {
            SOUTH => (x, self.trick + h + 1),
            1 => (x - w - gap, self.trick + (h + 1) / 2),
            NORTH => (x, self.trick),
            _ => (x + w + gap, self.trick + (h + 1) / 2),
        }
    }

    /// Where a seat's cards come from and tricks go to.
    pub fn seat_corner(&self, seat: Seat) -> (i32, i32) {
        let (w, h) = (self.size.width(), self.size.height());
        let (x, y) = self.spot(seat);
        match seat {
            SOUTH => (x, self.hand_y - h / 2),
            1 => (-w / 2, y),
            NORTH => (x, 1 - h / 2),
            _ => (self.table - w / 2, y),
        }
    }

    /// Distance from one card in the hand to the next.
    fn pitch(&self, count: usize) -> i32 {
        let w = self.size.width();
        let room = self.cols - 2 - w;
        (room / (count as i32 - 1).max(1)).min(w)
    }

    pub fn hand_x(&self, count: usize, at: usize) -> i32 {
        let pitch = self.pitch(count);
        let wide = pitch * (count as i32 - 1) + self.size.width();
        (self.cols - wide) / 2 + pitch * at as i32
    }
}

pub fn draw(app: &App, buffer: &mut Buffer, colors: Colors) {
    let four = app.settings.four_colors;
    let mut paint = Paint {
        buffer,
        colors,
        four,
    };
    paint.felt();
    if app.size.0 < SMALLEST.0 || app.size.1 < SMALLEST.1 {
        too_small(&mut paint);
    } else {
        match app.page {
            Page::Menu => menu(app, &mut paint),
            Page::Table => table(app, &mut paint),
            Page::Settings => settings(app, &mut paint),
            Page::Help(page) => pages(app, &mut paint, page),
        }
    }
    paint.settle();
}

fn too_small(paint: &mut Paint) {
    let (cols, rows) = (paint.cols(), paint.rows());
    let lines = [
        "The table needs a window".to_string(),
        format!("of 80 by 24. This is {cols} by {rows}."),
        "q leaves; the game is saved.".to_string(),
    ];
    for (i, line) in lines.iter().enumerate() {
        paint.centered(0, cols, rows / 2 - 1 + i as i32, line, INK);
    }
}

/// Text in which suits have their colors.
fn suited(paint: &mut Paint, x: i32, y: i32, text: &str, ink: Rgb, bold: bool) {
    for (i, letter) in text.chars().enumerate() {
        let suit = SUITS.into_iter().find(|s| s.symbol() == letter);
        let (glyph, ink) = match suit {
            Some(suit) => (paint.symbol(suit), paint.suit_light(Some(suit))),
            None => (letter, ink),
        };
        let glyph = glyph.to_string();
        if bold {
            paint.bold(x + i as i32, y, &glyph, ink);
        } else {
            paint.text(x + i as i32, y, &glyph, ink);
        }
    }
}

// ---- Menu, settings and help ----

fn menu(app: &App, paint: &mut Paint) {
    let (cols, rows) = (paint.cols(), paint.rows());
    let size = match rows {
        ..=28 => Size::Small,
        29..=39 => Size::Medium,
        _ => Size::Large,
    };
    let items = app.items();
    let needed = 2 + 2 + size.height() + 2 + items.len() as i32 + 2;
    let mut y = ((rows - 2 - needed) / 2).max(1);
    let title = "F I V E   H U N D R E D";
    paint.bold((cols - length(title)) / 2, y, title, GOLD);
    let line = "the card game Australia took to heart";
    paint.centered(0, cols, y + 1, line, SOFT);
    y += 3;
    // The five highest hearts when hearts are trumps.
    use crate::cards::{ACE, JACK, JOKER};
    let hearts = |rank| Card::new(Suit::Hearts, rank);
    let left_bower = Card::new(Suit::Diamonds, JACK);
    let top = [JOKER, hearts(JACK), left_bower, hearts(ACE), hearts(13)];
    let wide = size.width() + 1;
    let x = (cols - 5 * wide + 1) / 2;
    for (i, card) in top.into_iter().enumerate() {
        paint.card(x + i as i32 * wide, y, card, size, Pose::default());
    }
    y += size.height() + 1;
    let note = "the five highest cards when hearts are trumps";
    paint.centered(0, cols, y, note, SOFT);
    y += 2;
    for (i, item) in items.iter().enumerate() {
        let name = match item {
            Item::Resume => "Back to the table",
            Item::New => "New game",
            Item::Help => "How to play",
            Item::Settings => "Settings",
            Item::Quit => "Quit",
        };
        let text = format!(" {name:<17} ");
        let x = (cols - 19) / 2;
        if i == app.item {
            paint.picked(x, y, &text);
        } else {
            paint.text(x, y, &text, INK);
        }
        if *item == Item::Resume
            && let Some(game) = &app.game
        {
            paint.text(x + 21, y, &save::summary(game), SOFT);
        }
        y += 1;
    }
    if let Some((text, _)) = &app.note {
        paint.centered(0, cols, y + 1, text, WARM);
    }
    let keys = "arrows choose   Enter go   ? help   m sound   q quit";
    paint.centered(0, cols, rows - 1, keys, SOFT);
}

fn settings(app: &App, paint: &mut Paint) {
    let (cols, rows) = (paint.cols(), paint.rows());
    let (width, height) = (72, 17);
    let (x, y) = ((cols - width) / 2, (rows - height) / 2);
    paint.board(x, y, width, height, "Settings");
    let chosen = &app.settings;
    let misere = match chosen.misere {
        MisereRule::AfterSeven => "only over a bid of seven",
        MisereRule::AnyTime => "at any time",
        MisereRule::Never => "not at all",
    };
    let sound = match (app.has_sound(), app.muted) {
        (false, _) => "off (started without)",
        (_, true) => "off",
        _ => "on",
    };
    let lines = [
        (
            "Pace",
            chosen.pace.name(),
            "How long cards and players take. f changes it at the table.",
        ),
        (
            "After a trick",
            if chosen.wait {
                "wait for Enter"
            } else {
                "go on"
            },
            "Time to look at the four cards before they are swept away.",
        ),
        (
            "Suit colors",
            if chosen.four_colors { "four" } else { "two" },
            "Four gives clubs and diamonds colors of their own.",
        ),
        (
            "Sound",
            sound,
            "Soft card noises and a few notes. m switches it anywhere.",
        ),
        (
            "Misère",
            misere,
            "When it may be bid. Counts from the next new game.",
        ),
    ];
    for (i, (name, value, about)) in lines.into_iter().enumerate() {
        let row = y + 2 + i as i32 * 2;
        paint.text(x + 4, row, name, INK);
        let value = format!(" {value} ");
        if i == app.setting {
            paint.picked(x + 24, row, &value);
            paint.text(x + 4, y + height - 4, about, SOFT);
        } else {
            paint.text(x + 24, row, &value, INK);
        }
    }
    let keys = "up and down choose   Enter changes   q back";
    paint.text(x + 4, y + height - 2, keys, SOFT);
}

/// Breaks help text into lines of at most `width`.
fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut lines = Vec::new();
    for part in text.lines() {
        if part.is_empty() || part.starts_with([' ', '#']) {
            lines.push(part.to_string());
            continue;
        }
        let mut line = String::new();
        for word in part.split_whitespace() {
            if !line.is_empty() && line.chars().count() + 1 + word.chars().count() > width {
                lines.push(std::mem::take(&mut line));
            }
            if !line.is_empty() {
                line.push(' ');
            }
            line += word;
        }
        lines.push(line);
    }
    lines
}

fn pages(app: &App, paint: &mut Paint, page: usize) {
    let (cols, rows) = (paint.cols(), paint.rows());
    let width = (cols - 2).min(88);
    let (name, text) = help::PAGES[page];
    let lines = wrap(text, width as usize - 6);
    let height = (rows - 1).min(27);
    let (x, y) = ((cols - width) / 2, (rows - 1 - height) / 2);
    paint.board(x, y, width, height, name);
    let count = format!(" {} of {} ", page + 1, help::PAGES.len());
    paint.text(x + width - 2 - length(&count), y, &count, SOFT);
    let room = (height - 2) as usize;
    let last = lines.len().saturating_sub(room);
    let from = app.scroll.min(last);
    for (i, line) in lines.iter().skip(from).take(room).enumerate() {
        let row = y + 1 + i as i32;
        match line.strip_prefix("# ") {
            Some(heading) => paint.bold(x + 3, row, heading, GOLD),
            None => suited(paint, x + 3, row, line, INK, false),
        }
    }
    let more = match (from > 0, from < last) {
        (false, false) => "",
        (true, true) => "up and down for more   ",
        (true, false) => "up for more   ",
        (false, true) => "down for more   ",
    };
    let keys = format!("{more}left and right turn the page   q back");
    paint.centered(0, cols, rows - 1, &keys, SOFT);
}

// ---- The table ----

fn table(app: &App, paint: &mut Paint) {
    let Some(view) = app.view() else { return };
    let layout = Layout::new(app.size);
    top_line(app, paint);
    seats(app, paint, &view, &layout);
    sheet(app, paint, &view, &layout);
    let asking = app.ask.is_some();
    match (view.phase, &view.table) {
        (Phase::Auction, _) if app.stage != Stage::Deal => bid_table(app, paint, &view, &layout),
        (Phase::Auction | Phase::Kitty | Phase::Joker, _) => kitty(app, paint, &view, &layout),
        (_, Some(table)) if app.show_last => {
            if let Some((trick, winner)) = table.last {
                let y = layout.trick;
                paint.bold(
                    layout.middle() - layout.size.width() - 9,
                    y,
                    "Last trick",
                    GOLD,
                );
                lay_trick(paint, &layout, table, &trick, Some(winner), None);
            }
        }
        (_, Some(table)) => trick(app, paint, table, &layout),
        _ => {}
    }
    hand(app, paint, &view, &layout);
    // Above the hand, so that a card on its way is not hidden.
    if let Stage::Fly { seat, card, from } = app.stage {
        let to = layout.spot(seat);
        let (x, y) = between(from, to, app.progress());
        paint.card(x, y, card, layout.size, Pose::default());
    }
    if asking {
        question(app, paint, &layout);
    }
    if app.stage == Stage::Result {
        result(app, paint, &layout);
    }
    message(app, paint, &view, &layout);
}

fn between(from: (i32, i32), to: (i32, i32), part: f32) -> (i32, i32) {
    // Fast at first, and soft at the end.
    let part = 1.0 - (1.0 - part) * (1.0 - part);
    let mix = |a: i32, b: i32| a + ((b - a) as f32 * part).round() as i32;
    (mix(from.0, to.0), mix(from.1, to.1))
}

fn top_line(app: &App, paint: &mut Paint) {
    let cols = paint.cols();
    let done = app.stage == Stage::Result;
    let hand = app
        .game
        .as_ref()
        .map_or(1, |g| g.records().len() + usize::from(!done));
    paint.bold(1, 0, "FIVE HUNDRED", GOLD);
    paint.text(15, 0, &format!("hand {}", hand.max(1)), SOFT);
    let sound = if app.muted { "sound off" } else { "sound on" };
    let text = format!(
        "pace {}   {sound}   ? help   q menu",
        app.settings.pace.name()
    );
    paint.text(cols - 1 - length(&text), 0, &text, SOFT);
}

/// What stands beside a name: the bid, or what the seat does.
fn doing(app: &App, view: &View, seat: Seat) -> (String, Rgb) {
    if let Some(contract) = view.contract {
        if contract.by == seat {
            return (contract.bid.to_string(), GOLD);
        }
        if App::sits_out(view, seat) {
            return ("sits out".into(), SOFT);
        }
        return (String::new(), SOFT);
    }
    match view.last_call(seat) {
        Some(Call::Bid(bid)) if view.high() == Some(bid) => (bid.to_string(), GOLD),
        Some(Call::Bid(bid)) => (bid.to_string(), INK),
        Some(Call::Pass) => ("pass".into(), SOFT),
        None if seat != SOUTH
            && view.turn == seat
            && view.phase == Phase::Auction
            && app.stage != Stage::Deal =>
        {
            ("...".into(), SOFT)
        }
        None => (String::new(), SOFT),
    }
}

fn pips(taken: u8) -> String {
    "■".repeat(taken as usize)
}

fn seats(app: &App, paint: &mut Paint, view: &View, layout: &Layout) {
    let resting = matches!(app.stage, Stage::Rest | Stage::Gather);
    let winner = view.table.and_then(|t| t.last).map(|last| last.1);
    for (seat, name) in SEAT_NAMES.into_iter().enumerate() {
        let turn = if resting {
            winner == Some(seat)
        } else {
            view.turn == seat && !matches!(app.stage, Stage::Deal | Stage::Result)
        };
        let mark = if turn { "▸" } else { " " };
        let dealer = if view.dealer == seat { " dealer" } else { "" };
        let ink = if turn { GOLD } else { INK };
        let (call, call_ink) = doing(app, view, seat);
        let taken = view.table.map_or(0, |t| t.taken[seat]);
        let count = match &view.table {
            Some(table) => table.count(seat),
            None => {
                10 + if view.contract.is_some_and(|c| c.by == seat) {
                    3
                } else {
                    0
                }
            }
        };
        let count = if App::sits_out(view, seat) { 0 } else { count };
        if seat == SOUTH || seat == NORTH {
            // One line: name, bid and tricks around the middle.
            let y = if seat == NORTH { 1 } else { layout.own };
            let role = if seat == NORTH { " (partner)" } else { "" };
            let mut x = layout.middle() - (1 + length(name) + length(role)) / 2;
            paint.bold(x, y, &format!("{mark}{name}"), ink);
            x += 1 + length(name);
            paint.text(x, y, role, SOFT);
            x += length(role);
            paint.text(x, y, dealer, SOFT);
            x += length(dealer) + 2;
            suited(paint, x, y, &call, call_ink, true);
            if !call.is_empty() {
                x += length(&call) + 2;
            }
            paint.text(x, y, &pips(taken), GOLD);
            if seat == NORTH {
                paint.backs(layout.middle() - count as i32 / 2, 2, count, turn);
            }
            continue;
        }
        // The result needs their place in a small window.
        if app.stage == Stage::Result && layout.table < 72 {
            continue;
        }
        let x = if seat == 1 { 1 } else { layout.table - 10 };
        let y = layout.trick + layout.size.height() / 2 - 1;
        paint.bold(x, y, &format!("{mark}{name}"), ink);
        paint.backs(x + 1, y + 1, count.min(8), turn);
        paint.backs(x + 1, y + 2, count.saturating_sub(8), turn);
        suited(paint, x + 1, y + 3, &call, call_ink, true);
        paint.text(x + 1, y + 4, &pips(taken.min(5)), GOLD);
        paint.text(x + 1, y + 5, &pips(taken.saturating_sub(5)), GOLD);
        paint.text(x, y - 1, dealer, SOFT);
    }
}

/// The score sheet on the right.
fn sheet(app: &App, paint: &mut Paint, view: &View, layout: &Layout) {
    let x = layout.table;
    let width = layout.cols - x - 1;
    let height = (layout.own - 1).min(26);
    paint.board(x, 1, width, height, "Score");
    let inside = width - 4;
    let mut y = 2;
    // Until the cards are away, the old score stands.
    let records = app.game.as_ref().map_or(&[][..], |g| g.records());
    let settled = view.phase != Phase::Done || app.stage == Stage::Result;
    let records = &records[..records.len() - usize::from(!settled)];
    let scores = records.last().map_or([0; 2], |r| r.scores);
    for (name, score) in ["You & North", "West & East"].into_iter().zip(scores) {
        paint.text(x + 2, y, name, INK);
        let text = score.to_string();
        paint.bold(x + 2 + inside - length(&text), y, &text, INK);
        // The road from minus 500 to 500.
        let place = |score: i32| (score.clamp(-500, 500) + 500) * (inside - 1) / 1000;
        for i in 0..inside {
            let passed = (place(0).min(place(score))..=place(0).max(place(score))).contains(&i);
            let (glyph, ink) = match i {
                i if i == place(score) => ("●", if score < 0 { WARM } else { GOLD }),
                i if i == place(0) => ("┼", SOFT),
                _ if passed => ("━", if score < 0 { WARM } else { GOLD }),
                _ => ("─", (70, 112, 90)),
            };
            paint.text(x + 2 + i, y + 1, glyph, ink);
        }
        y += 2;
    }
    if height >= 16 {
        y += 1;
    }
    if let Some(contract) = view.contract {
        let who = if contract.by == SOUTH {
            "you"
        } else {
            SEAT_NAMES[contract.by]
        };
        suited(
            paint,
            x + 2,
            y,
            &format!("{} by {who}", contract.bid),
            GOLD,
            true,
        );
        let value = contract.bid.value().to_string();
        if !contract.bid.misere() {
            paint.text(x + 2 + inside - length(&value), y, &value, SOFT);
        }
        let taken = view.table.map_or(0, |t| t.side_taken(side(contract.by)));
        let line = match contract.bid {
            Bid::Tricks(n, _) => format!("has {taken}, needs {n}"),
            _ => "must win no trick".into(),
        };
        // An open hand needs the line in a small window.
        if view.open.is_some() && contract.by != SOUTH {
            y -= 1;
        } else {
            paint.text(x + 2, y + 1, &line, INK);
        }
        if let (None, Some(table)) = (contract.bid.trump(), &view.table) {
            let suit = table
                .joker_suit
                .map_or("free".into(), |s| format!("in {}", s.symbol()));
            suited(paint, x + 2, y + 2, &format!("joker {suit}"), SOFT, false);
            y += 1;
        }
        y += 2;
    } else {
        paint.text(x + 2, y, "no contract yet", SOFT);
        y += 1;
    }
    let end = height;
    if let (Some(open), Some(contract)) = (view.open, view.contract)
        && contract.by != SOUTH
        && view.phase == Phase::Play
    {
        let who = SEAT_NAMES[contract.by];
        let joker = open.has(crate::cards::JOKER);
        let heading = if joker {
            format!("{who}: joker and")
        } else {
            format!("{who}'s cards")
        };
        paint.bold(x + 2, y, &heading, GOLD);
        open_hand(paint, x + 2, y + 1, open);
        return;
    }
    if height >= 16 {
        y += 1;
    }
    let heading = format!(
        "{:<w$}{:>5}{:>5}",
        "Hands",
        "we",
        "they",
        w = inside as usize - 10
    );
    paint.text(x + 2, y, &heading, SOFT);
    y += 1;
    let room = (end - y).max(0) as usize;
    let skip = records.len().saturating_sub(room);
    for record in &records[skip..] {
        let name = match record.contract {
            Some(contract) => {
                let who = ["you", "W", "N", "E"][contract.by];
                format!("{} {who}", contract.bid)
            }
            None => "all passed".into(),
        };
        let name = name.replace("Open mis.", "Open").replace("Misère", "Mis.");
        suited(paint, x + 2, y, &name, INK, false);
        if record.contract.is_some() {
            for (i, points) in record.points.into_iter().enumerate() {
                let text = points.to_string();
                let ink = if points < 0 { WARM } else { INK };
                let right = x + 2 + inside - 5 * (1 - i as i32);
                paint.text(right - length(&text), y, &text, ink);
            }
        }
        y += 1;
    }
}

fn open_hand(paint: &mut Paint, x: i32, y: i32, open: Cards) {
    let mut row = y;
    for suit in SUITS {
        let mut cards: Vec<Card> = open.keep(|c| c.suit() == Some(suit)).iter().collect();
        cards.reverse();
        let names: Vec<&str> = cards.iter().map(|c| c.rank_text()).collect();
        let names = if names.is_empty() {
            "-".into()
        } else {
            names.join(" ")
        };
        suited(
            paint,
            x,
            row,
            &format!("{} {names}", suit.symbol()),
            INK,
            false,
        );
        row += 1;
    }
}

fn kitty(app: &App, paint: &mut Paint, view: &View, layout: &Layout) {
    let (w, h) = (layout.size.width(), layout.size.height());
    let y = layout.trick + (h + 1) / 2;
    let mine = view.contract.is_some_and(|c| c.by == SOUTH);
    let text = match (view.phase, view.contract) {
        (Phase::Auction, _) => "The kitty".to_string(),
        (_, Some(contract)) if mine => {
            let bid = contract.bid;
            match bid {
                Bid::Tricks(n, _) => format!("Your contract: {bid}, {n} tricks to win"),
                _ => format!("Your contract: {bid}, not one trick"),
            }
        }
        (_, Some(contract)) => {
            let who = SEAT_NAMES[contract.by];
            format!("{who} has it with {} and takes the kitty", contract.bid)
        }
        _ => String::new(),
    };
    let width = layout.table;
    suited(paint, (width - length(&text)) / 2, y - 2, &text, GOLD, true);
    if mine && view.phase == Phase::Kitty {
        let count = app.marked.len() as i32;
        let x = (width - 3 * (w + 1) + 1) / 2;
        for (i, card) in app.marked.iter().enumerate() {
            paint.card(
                x + i as i32 * (w + 1),
                y,
                card,
                layout.size,
                Pose::default(),
            );
        }
        for i in count..3 {
            paint.centered(x + i * (w + 1), w, y + h / 2, "· · ·", SOFT);
        }
        paint.centered(0, width, y + h, "to put away", SOFT);
    } else if app.ask.is_none() {
        for i in 0..3 {
            paint.back(layout.middle() - w / 2 - 3 + i * 3, y, layout.size);
        }
    }
}

fn bid_table(app: &App, paint: &mut Paint, view: &View, layout: &Layout) {
    let (width, height) = (39, 11);
    let x = layout.middle() - width / 2;
    let y = layout.trick + (2 * layout.size.height() + 1 - height) / 2;
    paint.board(x, y, width, height, "What will you bid?");
    let mine = app.your_turn(Phase::Auction);
    if !mine {
        paint.board(x, y, width, height, "The bidding");
    }
    paint.text(x + 2, y + 1, "tricks", SOFT);
    let column = |i: usize| x + 9 + i as i32 * 6;
    for (i, suit) in SUITS.into_iter().map(Some).chain([None]).enumerate() {
        let name = suit.map_or("NT".into(), |s| paint.symbol(s).to_string());
        let ink = paint.suit_light(suit);
        paint.bold(column(i) + 4 - length(&name), y + 1, &name, ink);
    }
    let high = view.high();
    let cell = |paint: &mut Paint, at: i32, row: i32, text: &str, bid: Bid, here: bool| {
        if here {
            paint.picked(at, row, text);
        } else if high == Some(bid) {
            paint.bold(at, row, text, GOLD);
        } else if view.may_bid(bid) {
            paint.text(at, row, text, INK);
        } else {
            paint.faint(at, row, text, (78, 108, 92));
        }
    };
    for (i, line) in LINES.into_iter().enumerate() {
        let row = y + 2 + i as i32;
        let here = mine && app.bid.0 == i;
        match line {
            Line::Tricks(n) => {
                paint.text(
                    x + 4,
                    row,
                    &format!("{n:>2}"),
                    if here { GOLD } else { INK },
                );
                for (c, suit) in SUITS.into_iter().map(Some).chain([None]).enumerate() {
                    let bid = Bid::Tricks(n, suit);
                    let high = high == Some(bid);
                    let text = if high {
                        format!("[{}]", bid.value())
                    } else {
                        format!(" {} ", bid.value())
                    };
                    let at = column(c) + 5 - length(&text);
                    cell(paint, at, row, &text, bid, here && app.bid.1 == c);
                }
            }
            Line::Misere | Line::OpenMisere => {
                let (bid, text) = if line == Line::Misere {
                    (Bid::Misere, "Misère 250")
                } else {
                    (Bid::OpenMisere, "Open misère 500")
                };
                let text = if high == Some(bid) {
                    format!("[{text}]")
                } else {
                    format!(" {text} ")
                };
                cell(paint, x + 2, row, &text, bid, here);
                let about = if line == Line::Misere {
                    "win no trick, alone"
                } else {
                    "same, cards open"
                };
                paint.faint(x + 37 - length(about), row, about, SOFT);
            }
            Line::Pass => {
                if here {
                    paint.picked(x + 2, row, " Pass ");
                } else {
                    paint.text(x + 2, row, " Pass ", INK);
                }
            }
        }
    }
}

fn trick(app: &App, paint: &mut Paint, table: &Table, layout: &Layout) {
    let complete = table.trick.is_empty()
        && matches!(app.stage, Stage::Fly { .. } | Stage::Rest | Stage::Gather);
    match table.last {
        Some((trick, winner)) if complete => {
            if app.stage == Stage::Gather {
                let to = layout.seat_corner(winner);
                for (seat, card) in trick
                    .cards()
                    .filter(|c| c.0 != winner)
                    .chain(trick.cards().filter(|c| c.0 == winner))
                {
                    let (x, y) = between(layout.spot(seat), to, app.progress());
                    paint.card(x, y, card, layout.size, Pose::default());
                }
                return;
            }
            let flying = match app.stage {
                Stage::Fly { seat, .. } => Some(seat),
                _ => None,
            };
            let shown = flying.is_none().then_some(winner);
            lay_trick(paint, layout, table, &trick, shown, flying);
        }
        _ => {
            let flying = match app.stage {
                Stage::Fly { seat, .. } => Some(seat),
                _ => None,
            };
            if table.trick.is_empty() && app.stage != Stage::Result && app.ask.is_none() {
                let s = if table.turn == SOUTH { "" } else { "s" };
                let first = if table.last.is_none() {
                    "to the first trick"
                } else {
                    "to the next trick"
                };
                let text = format!("{} lead{s} {first}", SEAT_NAMES[table.turn]);
                let y = layout.trick + layout.size.height();
                paint.centered(0, layout.table, y, &text, SOFT);
            }
            let winning = table.winning().map(|w| w.0).filter(|_| flying.is_none());
            lay_trick(paint, layout, table, &table.trick, winning, flying);
        }
    }
}

/// The cards of a trick at their seats, the winning one with a strong frame.
fn lay_trick(
    paint: &mut Paint,
    layout: &Layout,
    table: &Table,
    trick: &Trick,
    winner: Option<Seat>,
    flying: Option<Seat>,
) {
    for (seat, card) in trick.cards() {
        if flying == Some(seat) {
            continue;
        }
        let (x, y) = layout.spot(seat);
        let pose = Pose {
            off: false,
            chosen: winner == Some(seat),
        };
        paint.card(x, y, card, layout.size, pose);
        // Which suit a joker that was led asks for.
        if table.free_joker(card)
            && trick.cards().next().is_some_and(|first| first.1 == card)
            && let Some(led) = trick.led
        {
            suited(
                paint,
                x,
                y - 1,
                &format!("asks {}", led.symbol()),
                GOLD,
                true,
            );
        }
    }
}

/// The player's own cards along the bottom.
fn hand(app: &App, paint: &mut Paint, view: &View, layout: &Layout) {
    let cards = app.sorted(view);
    let shown = if app.stage == Stage::Deal {
        (app.progress() * cards.len() as f32).ceil() as usize
    } else {
        cards.len()
    };
    let playing = app.your_turn(Phase::Play);
    let discarding = app.your_turn(Phase::Kitty);
    let legal = view.legal();
    let out = App::sits_out(view, SOUTH);
    let bid = if app.your_turn(Phase::Auction) {
        app.bid_at()
    } else {
        None
    };
    let count = cards.len();
    let label = layout.hand_y + layout.size.height();
    for (i, &card) in cards.iter().enumerate().take(shown) {
        let here = (playing || discarding) && app.card == i && app.ask.is_none();
        let marked = app.marked.has(card);
        let x = layout.hand_x(count, i);
        let up = i32::from(here || marked);
        let pose = Pose {
            off: out || playing && !legal.has(card) || marked,
            chosen: here,
        };
        paint.card(x, layout.hand_y - up, card, layout.size, pose);
        let wide = layout.pitch(count).min(layout.size.width());
        let middle = x + (wide - 1) / 2;
        if discarding || playing && legal.has(card) {
            let key = KEYS[i].to_string();
            let key = if marked { format!("{key}×") } else { key };
            if here {
                paint.picked(middle - 1, label, &format!(" {key} "));
            } else {
                paint.text(middle, label, &key, INK);
            }
            if app.fresh.has(card) && !here {
                paint.text(middle + length(&key), label, "*", GOLD);
            }
        } else if let Some(Bid::Tricks(_, Some(trump))) = bid
            && suit_in(card, Some(trump), None) == Some(trump)
        {
            // What would be a trump with the bid under the cursor.
            suited(paint, middle, label, &trump.symbol().to_string(), INK, true);
        }
    }
}

fn question(app: &App, paint: &mut Paint, layout: &Layout) {
    let Some(ask) = &app.ask else { return };
    let (width, height) = (39, 6);
    let x = layout.middle() - width / 2;
    let y = layout.trick + (2 * layout.size.height() + 1 - height) / 2;
    let title = if ask.lead {
        "Which suit must they follow?"
    } else {
        "Does the joker get a suit?"
    };
    paint.board(x, y, width, height, title);
    let mut at = x + 3;
    for (i, option) in ask.options.iter().enumerate() {
        let name = match option {
            Some(suit) => paint.symbol(*suit).to_string(),
            None => "no suit".into(),
        };
        let text = format!(" {} {name} ", i + 1);
        if i == ask.at {
            paint.picked(at, y + 2, &text);
        } else {
            paint.text(at, y + 2, &text, INK);
        }
        at += length(&text);
    }
    let about = match (ask.lead, ask.options[ask.at]) {
        (true, _) => "Suits that were not led before.".to_string(),
        (_, None) => "It can win any trick.".into(),
        (_, Some(suit)) => format!("Highest of the {}, no more.", suit.name()),
    };
    paint.text(x + 3, y + 4, &about, SOFT);
}

fn result(app: &App, paint: &mut Paint, layout: &Layout) {
    let Some(game) = &app.game else { return };
    let Some(record) = game.records().last() else {
        return;
    };
    let (width, height) = (50, 10);
    let x = layout.middle() - width / 2;
    let y = layout.trick + (2 * layout.size.height() + 1 - height) / 2;
    let winner = game.winner();
    let title = match winner {
        Some(0) => "You and North win the game!",
        Some(_) => "West and East win the game",
        None => "The hand is over",
    };
    paint.board(x, y, width, height, title);
    let lines = match record.contract {
        None => [
            "All four passed.".to_string(),
            "The cards are thrown in.".into(),
        ],
        Some(contract) => {
            let own = side(contract.by);
            let made = record.points[own] > 0;
            let who = SEAT_NAMES[contract.by];
            let with = SEAT_NAMES[partner(contract.by)];
            let first = match contract.bid {
                Bid::Tricks(..) => format!(
                    "{who} bid {}, and took {} with {with}.",
                    contract.bid, record.taken
                ),
                bid if made => format!("{who} played {} and won no trick.", bid.words()),
                bid => format!("{who} played {} and won a trick.", bid.words()),
            };
            let slam = record.taken == 10 && contract.bid.value() < 250;
            let second = match (made, slam) {
                (true, true) => "All ten: that is worth 250!",
                (true, _) => "Contract made!",
                _ if own == 0 => "Contract failed. Better luck next hand.",
                _ => "Contract failed: well defended!",
            };
            [first, second.into()]
        }
    };
    suited(paint, x + 3, y + 2, &lines[0], INK, false);
    paint.text(x + 3, y + 3, &lines[1], GOLD);
    for (i, name) in ["You & North", "West & East"].into_iter().enumerate() {
        let row = y + 5 + i as i32;
        let (points, score) = (record.points[i], record.scores[i]);
        let ink = if points < 0 { WARM } else { INK };
        paint.text(x + 3, row, name, INK);
        paint.text(x + 18, row, &format!("{points:>+5}"), ink);
        paint.bold(x + 27, row, &format!("{score:>5}"), INK);
    }
    let next = match winner {
        Some(_) => "Enter: the menu".into(),
        None => format!(
            "Enter: next hand, {} next to deal",
            dealer_next(game.dealer())
        ),
    };
    paint.text(x + 3, y + 8, &next, SOFT);
}

fn dealer_next(dealer: Seat) -> &'static str {
    let next = left(dealer);
    if next == SOUTH {
        "you are"
    } else {
        ["", "West is", "North is", "East is"][next]
    }
}

/// What the bid under the cursor means.
fn about_bid(view: &View, bid: Option<Bid>) -> String {
    let Some(bid) = bid else {
        return "Pass: you are out of the bidding for this hand.".into();
    };
    let value = bid.value();
    let what = match bid {
        Bid::Tricks(n, Some(suit)) => format!("win {n} of 10 tricks, {} are trumps", suit.name()),
        Bid::Tricks(n, None) => format!("win {n} of 10 tricks without trumps"),
        Bid::Misere => "win no trick at all, without North's help".into(),
        Bid::OpenMisere => "win no trick, your cards open after the first".into(),
    };
    let low = if view.may_bid(bid) { "" } else { " (not now)" };
    format!("{bid}: {what}. +{value} or -{value}.{low}")
}

fn message(app: &App, paint: &mut Paint, view: &View, layout: &Layout) {
    let (cols, y) = (paint.cols(), layout.rows - 2);
    let yours = app.stage == Stage::Yours;
    let (text, ink) = match &app.note {
        Some((text, Tone::Hint)) => (format!("Hint: {text}"), GOLD),
        Some((text, Tone::Wrong)) => (text.clone(), WARM),
        None if app.show_last => {
            let winner = view.table.and_then(|t| t.last).map_or(SOUTH, |l| l.1);
            (
                format!("{} won it. Any key goes back.", SEAT_NAMES[winner]),
                INK,
            )
        }
        None if yours && app.ask.is_none() => match view.phase {
            Phase::Auction => (about_bid(view, app.bid_at()), INK),
            Phase::Kitty if app.marked.len() == 3 => ("Enter puts these three away.".into(), INK),
            Phase::Kitty => {
                let left = 3 - app.marked.len();
                let new = if app.fresh.is_empty() {
                    ""
                } else {
                    " Cards from the kitty have a *."
                };
                (format!("Choose {left} more to put away.{new}"), INK)
            }
            _ => {
                let led = view.table.and_then(|t| t.trick.led);
                let text = match led {
                    None => "Your lead: any card that is lit.".to_string(),
                    Some(led) => {
                        let table = view.table.as_ref();
                        let follow = view
                            .legal()
                            .iter()
                            .all(|c| table.is_some_and(|t| t.suit(c) == Some(led)));
                        if follow {
                            format!("Follow with {}.", led.name())
                        } else {
                            format!("You have no {}: play what you like.", led.name())
                        }
                    }
                };
                let text = match text.strip_prefix("You have") {
                    Some(_) if view.legal().len() < view.hand.len() => {
                        "You cannot follow: the joker has to go.".into()
                    }
                    _ => text,
                };
                (format!("{} {text}", app.news), INK)
            }
        },
        None if app.stage == Stage::Rest && app.settings.wait => {
            (format!("{} Enter goes on.", app.news), INK)
        }
        None if app.stage == Stage::Result => (String::new(), INK),
        None => (app.news.clone(), INK),
    };
    let x = ((cols - length(&text)) / 2).max(1);
    suited(paint, x, y, &text, ink, false);
    let keys = match (app.stage, view.phase) {
        (Stage::Result, _) => "Enter go on   ? help   q menu",
        (Stage::Yours, _) if app.ask.is_some() => "arrows choose   Enter take it   h hint",
        (Stage::Yours, Phase::Auction) => {
            "arrows choose   Enter bid   p pass   6-0 tricks   h hint   f pace"
        }
        (Stage::Yours, Phase::Kitty) => {
            "arrows choose   Space or its key: put away, take back   h hint"
        }
        (Stage::Yours, _) => {
            "arrows choose   Enter play   or a card's key   h hint   t last trick   f pace"
        }
        _ => "Enter hurry   f pace   m sound   q menu",
    };
    paint.centered(0, cols, y + 1, keys, SOFT);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_smallest_window_holds_the_table() {
        for cols in 80..200 {
            for rows in 24..70 {
                let layout = Layout::new((cols, rows));
                let h = layout.size.height();
                assert!(layout.trick >= 3, "{cols}x{rows}");
                assert!(layout.trick + 2 * h < layout.own, "{cols}x{rows}");
                assert!(layout.own < layout.hand_y - 1, "{cols}x{rows}");
                assert!(layout.hand_y + h < i32::from(rows) - 2, "{cols}x{rows}");
                for count in 1..=13 {
                    assert!(layout.hand_x(count, 0) >= 0);
                    let end = layout.hand_x(count, count - 1) + layout.size.width();
                    assert!(end <= i32::from(cols), "{cols}x{rows}");
                    assert!(count < 2 || layout.pitch(count) >= 4);
                }
                assert!(
                    layout.spot(1).0 >= 10
                        && layout.spot(3).0 + layout.size.width() <= layout.table - 10
                );
            }
        }
    }

    #[test]
    fn help_fits_a_line() {
        for (name, text) in help::PAGES {
            for line in wrap(text, 72) {
                assert!(line.chars().count() <= 72, "{name}: {line}");
            }
        }
    }
}
