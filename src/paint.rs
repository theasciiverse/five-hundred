//! Drawing on a grid of cells: colors, felt, cards and boxes.

use ratatui::buffer::Buffer;
use ratatui::style::{Color, Modifier, Style, Stylize};

use crate::art::{self, Dab, Ink, Size};
use crate::cards::{Card, JOKER, Suit};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Colors {
    True,
    Palette,
    /// Only dim, normal, bold and reversed characters.
    None,
}

pub type Rgb = (u8, u8, u8);

pub const INK: Rgb = (232, 236, 222);
pub const SOFT: Rgb = (158, 188, 168);
pub const GOLD: Rgb = (246, 200, 88);
pub const WARM: Rgb = (255, 138, 118);
const BOX: Rgb = (14, 40, 32);
const PAPER: Rgb = (250, 246, 232);
const PAPER_OFF: Rgb = (118, 134, 122);
const SHADE: Rgb = (74, 80, 66);
const CHOSEN: Rgb = (246, 178, 40);
const SKY: Rgb = (168, 212, 226);

fn color((r, g, b): Rgb) -> Color {
    Color::Rgb(r, g, b)
}

/// How a card lies there.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pose {
    /// It cannot be played now.
    pub off: bool,
    pub chosen: bool,
}

pub struct Paint<'a> {
    pub buffer: &'a mut Buffer,
    pub colors: Colors,
    /// Diamonds and clubs in colors of their own.
    pub four: bool,
}

impl Paint<'_> {
    pub fn cols(&self) -> i32 {
        i32::from(self.buffer.area.width)
    }

    pub fn rows(&self) -> i32 {
        i32::from(self.buffer.area.height)
    }

    fn mono(&self) -> bool {
        self.colors == Colors::None
    }

    fn cell(&mut self, x: i32, y: i32, glyph: char, style: Style) {
        if (0..self.cols()).contains(&x) && (0..self.rows()).contains(&y) {
            let cell = &mut self.buffer[(x as u16, y as u16)];
            cell.modifier = Modifier::empty();
            cell.set_char(glyph).set_style(style);
        }
    }

    /// Text that keeps the background it is written on.
    pub fn text(&mut self, x: i32, y: i32, text: &str, ink: Rgb) {
        self.styled(x, y, text, Style::new().fg(color(ink)));
    }

    pub fn bold(&mut self, x: i32, y: i32, text: &str, ink: Rgb) {
        self.styled(x, y, text, Style::new().fg(color(ink)).bold());
    }

    /// Less important, also without colors.
    pub fn faint(&mut self, x: i32, y: i32, text: &str, ink: Rgb) {
        let style = Style::new().fg(color(ink));
        self.styled(x, y, text, if self.mono() { style.dim() } else { style });
    }

    /// Text under the cursor.
    pub fn picked(&mut self, x: i32, y: i32, text: &str) {
        let style = if self.mono() {
            Style::new().bold().reversed()
        } else {
            Style::new().fg(color((30, 34, 24))).bg(color(GOLD)).bold()
        };
        self.styled(x, y, text, style);
    }

    fn styled(&mut self, x: i32, y: i32, text: &str, style: Style) {
        for (i, glyph) in text.chars().enumerate() {
            self.cell(x + i as i32, y, glyph, style);
        }
    }

    pub fn centered(&mut self, x: i32, width: i32, y: i32, text: &str, ink: Rgb) {
        self.text(x + (width - length(text)) / 2, y, text, ink);
    }

    /// The green cloth, lit from above the middle.
    pub fn felt(&mut self) {
        for y in 0..self.rows() {
            for x in 0..self.cols() {
                self.cell(x, y, ' ', Style::new().bg(self.green(x, y)));
            }
        }
    }

    fn green(&self, x: i32, y: i32) -> Color {
        if self.colors == Colors::Palette {
            return Color::Indexed(22);
        }
        let (cols, rows) = (self.cols(), self.rows());
        let dx = (2 * x - cols) as f32 / cols as f32;
        let dy = (2 * y - rows) as f32 / rows as f32 + 0.15;
        let far = (dx * dx * 0.8 + dy * dy * 0.7).min(1.0);
        let mix = |near: f32, edge: f32| (near + (edge - near) * far) as u8;
        color((mix(26.0, 8.0), mix(104.0, 50.0), mix(70.0, 36.0)))
    }

    /// The edge of a card: half a cell of it, and beyond that the cloth, or
    /// shade when the card lies on another one.
    fn rim(&mut self, x: i32, y: i32, glyph: char, ink: Rgb) {
        if !(0..self.cols()).contains(&x) || !(0..self.rows()).contains(&y) {
            return;
        }
        let green = self.green(x, y);
        let on_cloth = self.buffer[(x as u16, y as u16)].bg == green;
        let under = if on_cloth { green } else { color(SHADE) };
        self.cell(x, y, glyph, Style::new().fg(color(ink)).bg(under));
    }

    /// A dark board with a frame and a title.
    pub fn board(&mut self, x: i32, y: i32, width: i32, height: i32, title: &str) {
        let style = Style::new().fg(color((92, 140, 112))).bg(color(BOX));
        for row in 0..height {
            for col in 0..width {
                self.cell(x + col, y + row, frame(col, row, width, height), style);
            }
        }
        if !title.is_empty() {
            self.bold(x + 2, y, &format!(" {title} "), GOLD);
        }
    }

    pub fn symbol(&self, suit: Suit) -> char {
        if self.mono() && suit.red() {
            // Outlined, as there is no red.
            [' ', ' ', '♢', '♡'][suit as usize]
        } else {
            suit.symbol()
        }
    }

    /// The color of a suit's name on the dark table.
    pub fn suit_light(&self, suit: Option<Suit>) -> Rgb {
        match suit {
            Some(Suit::Hearts) => WARM,
            Some(Suit::Diamonds) if self.four => (255, 186, 92),
            Some(Suit::Diamonds) => WARM,
            Some(Suit::Clubs) if self.four => (140, 220, 140),
            _ => INK,
        }
    }

    fn suit_dark(&self, card: Card) -> Rgb {
        match card.suit() {
            None => (28, 92, 120),
            Some(Suit::Diamonds) if self.four => (206, 104, 10),
            Some(Suit::Clubs) if self.four => (22, 112, 54),
            _ if art::is_red(card) => (200, 26, 44),
            _ => (26, 28, 38),
        }
    }

    fn ink(&self, ink: Ink, card: Card) -> Rgb {
        match ink {
            Ink::Suit => self.suit_dark(card),
            Ink::Gold => (224, 166, 44),
            Ink::Skin => (240, 198, 160),
            Ink::Hair => (122, 78, 48),
            Ink::Dark => (40, 34, 40),
            Ink::Light if card == JOKER => (252, 250, 244),
            Ink::Light => (214, 226, 240),
            Ink::Sky => SKY,
            Ink::Wing => (128, 88, 58),
        }
    }

    pub fn card(&mut self, x: i32, y: i32, card: Card, size: Size, pose: Pose) {
        let (width, height) = (size.width(), size.height());
        let mono = self.mono();
        let paper = if pose.off { PAPER_OFF } else { PAPER };
        // Cards that cannot be played lie in the shade.
        let shade = |ink: Rgb| {
            let mix = |a: u8, b: u8| ((u16::from(a) * 2 + u16::from(b) * 3) / 5) as u8;
            if pose.off {
                (
                    mix(ink.0, paper.0),
                    mix(ink.1, paper.1),
                    mix(ink.2, paper.2),
                )
            } else {
                ink
            }
        };
        let base = Style::new().bg(color(paper));
        let base = if mono && pose.off { base.dim() } else { base };
        let edge = if pose.chosen { base.bold() } else { base };
        let rim = if pose.chosen { CHOSEN } else { paper };
        for row in 0..height {
            for col in 0..width {
                let glyph = frame(col, row, width, height);
                if !mono && glyph != ' ' {
                    self.rim(x + col, y + row, half(col, row, width, height), rim);
                    continue;
                }
                let glyph = match glyph {
                    '─' if pose.off && mono => '┄',
                    '│' if pose.off && mono => '┆',
                    glyph if pose.chosen => heavy(glyph),
                    glyph => glyph,
                };
                self.cell(x + col, y + row, glyph, edge);
            }
        }
        let symbols = [0, 1, 2, 3].map(|i| self.symbol(crate::cards::SUITS[i]));
        let face = art::face(card, size, |suit| symbols[suit as usize]);
        for row in 0..height - 2 {
            for col in 0..width - 2 {
                let Some(dab) = face.get(col as usize, row as usize) else {
                    continue;
                };
                let (glyph, style) = match dab {
                    Dab::Letter(glyph, ink) => {
                        let style = base.fg(color(shade(self.ink(ink, card))));
                        (glyph, if pose.off { style } else { style.bold() })
                    }
                    Dab::Halves(upper, lower) if mono => {
                        let dark = |ink: Option<Ink>| {
                            let light = [Ink::Skin, Ink::Sky];
                            ink.is_some_and(|ink| {
                                !light.contains(&ink)
                                    && (ink != Ink::Light || card == JOKER)
                                    && (ink != Ink::Wing)
                            })
                        };
                        let glyph = match (dark(upper), dark(lower)) {
                            (true, true) => '█',
                            (true, false) => '▀',
                            (false, true) => '▄',
                            _ => ' ',
                        };
                        (glyph, base)
                    }
                    Dab::Halves(upper, lower) => {
                        let shown = |ink: Option<Ink>| {
                            color(ink.map_or(paper, |ink| shade(self.ink(ink, card))))
                        };
                        if upper == lower {
                            ('█', base.fg(shown(upper)))
                        } else if upper.is_none() {
                            ('▄', base.fg(shown(lower)))
                        } else {
                            ('▀', base.fg(shown(upper)).bg(shown(lower)))
                        }
                    }
                };
                self.cell(x + col + 1, y + row + 1, glyph, style);
            }
        }
    }

    pub fn back(&mut self, x: i32, y: i32, size: Size) {
        let (width, height) = (size.width(), size.height());
        let mono = self.mono();
        let blue = (52, 72, 140);
        let weave = Style::new().fg(color((122, 144, 214))).bg(color(blue));
        for row in 0..height {
            for col in 0..width {
                let edge = frame(col, row, width, height);
                if edge == ' ' {
                    let glyph = if (col + row) % 2 == 0 { '╱' } else { '╲' };
                    self.cell(x + col, y + row, glyph, weave);
                } else if mono {
                    self.cell(x + col, y + row, edge, weave);
                } else {
                    self.rim(x + col, y + row, half(col, row, width, height), blue);
                }
            }
        }
    }

    /// Small backs of cards in a row, as somebody across the table holds them.
    pub fn backs(&mut self, x: i32, y: i32, count: usize, turn: bool) {
        for i in 0..count as i32 {
            let blue = if turn {
                (150, 172, 244)
            } else {
                (104, 126, 200)
            };
            self.text(x + i, y, "▐", blue);
        }
    }

    /// Fits the finished picture to the colors of the terminal.
    pub fn settle(&mut self) {
        let colors = self.colors;
        if colors == Colors::True {
            return;
        }
        for cell in &mut self.buffer.content {
            for color in [&mut cell.fg, &mut cell.bg] {
                *color = match (*color, colors) {
                    (Color::Rgb(r, g, b), Colors::Palette) => Color::Indexed(nearest((r, g, b))),
                    (_, Colors::None) => Color::Reset,
                    (other, _) => other,
                };
            }
        }
    }
}

pub fn length(text: &str) -> i32 {
    text.chars().count() as i32
}

fn frame(col: i32, row: i32, width: i32, height: i32) -> char {
    let (first, last) = (col == 0, col == width - 1);
    let (top, bottom) = (row == 0, row == height - 1);
    match (top, bottom) {
        (true, _) if first => '╭',
        (true, _) if last => '╮',
        (_, true) if first => '╰',
        (_, true) if last => '╯',
        (true, _) | (_, true) => '─',
        _ if first || last => '│',
        _ => ' ',
    }
}

/// The inner half of a cell on the edge of a card.
fn half(col: i32, row: i32, width: i32, height: i32) -> char {
    match frame(col, row, width, height) {
        '╭' => '▗',
        '╮' => '▖',
        '╰' => '▝',
        '╯' => '▘',
        '─' if row == 0 => '▄',
        '─' => '▀',
        _ if col == 0 => '▐',
        _ => '▌',
    }
}

fn heavy(glyph: char) -> char {
    match glyph {
        '╭' => '┏',
        '╮' => '┓',
        '╰' => '┗',
        '╯' => '┛',
        '─' => '━',
        '│' => '┃',
        other => other,
    }
}

/// The nearest of the 240 fixed colors of a 256-color terminal.
fn nearest((r, g, b): Rgb) -> u8 {
    const LEVELS: [i32; 6] = [0, 95, 135, 175, 215, 255];
    let rgb = [r, g, b].map(i32::from);
    let step = |v: i32| (0..6).min_by_key(|&i| (LEVELS[i] - v).abs()).unwrap_or(0);
    let cube = rgb.map(step);
    let far =
        |other: [i32; 3]| -> i32 { rgb.iter().zip(other).map(|(a, b)| (a - b) * (a - b)).sum() };
    let gray = ((rgb.iter().sum::<i32>() / 3 - 3) / 10).clamp(0, 23);
    if far([8 + 10 * gray; 3]) < far(cube.map(|i| LEVELS[i])) {
        232 + gray as u8
    } else {
        (16 + 36 * cube[0] + 6 * cube[1] + cube[2]) as u8
    }
}
