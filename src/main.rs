//! Five Hundred: the card game 500 as Australia plays it, in the terminal.

mod ai;
#[cfg(target_os = "linux")]
mod alsa;
mod app;
mod art;
mod cards;
mod help;
mod paint;
mod rules;
mod save;
mod screen;
mod sound;
mod term;
#[cfg(test)]
mod tests;

use std::hash::{BuildHasher, Hasher};
use std::io::{self, IsTerminal, Write};
use std::process::ExitCode;
use std::time::{Duration, Instant};

use crossterm::event::{self, Event, KeyEventKind};
use log::{debug, info};
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;

use app::App;
use paint::Colors;
use save::Settings;
use sound::Sound;

const USAGE: &str = "\
Five Hundred: the card game 500 as Australia plays it

Usage: five-hundred [options]

Options:
  --mute                Start without sound (m turns it on)
  --no-sound            Never open a sound device
  --colors true|256|none
                        Colors to use (default: what the terminal reports)
  --pace slow|normal|quick|instant
                        How fast cards and players are, for this time
  --seed <n>            Deal the same cards every time
  --wav <file>          Write the sounds to a file and stop
  -h, --help            Show this help
  -V, --version         Show the version

The game explains itself: press ? for the rules and h for a hint.

Settings and the game in progress are in $XDG_STATE_HOME/five-hundred, usually
~/.local/state/five-hundred. LOG_LEVEL=debug writes a log to standard error,
or to five-hundred.log in that folder when standard error is the terminal.
";

struct Options {
    muted: bool,
    sound: bool,
    colors: Colors,
    pace: Option<save::Pace>,
    seed: u64,
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            // Not eprintln, which panics when the terminal has gone.
            let _ = writeln!(io::stderr(), "five-hundred: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let mut options = Options {
        muted: false,
        sound: true,
        colors: term::colors(),
        pace: None,
        // Randomly keyed by the system.
        seed: std::hash::RandomState::new().build_hasher().finish(),
    };
    let mut arguments = std::env::args().skip(1);
    while let Some(argument) = arguments.next() {
        let mut value = || arguments.next().ok_or(format!("{argument} needs a value"));
        match argument.as_str() {
            "--mute" => options.muted = true,
            "--no-sound" => options.sound = false,
            "--colors" | "--colours" => {
                options.colors = match value()?.as_str() {
                    "true" => Colors::True,
                    "256" => Colors::Palette,
                    "none" => Colors::None,
                    other => return Err(format!("unknown colors {other:?}")),
                }
            }
            "--pace" => {
                let text = value()?;
                let pace = app::pace(&text).ok_or(format!("unknown pace {text:?}"))?;
                options.pace = Some(pace);
            }
            "--seed" => {
                let text = value()?;
                options.seed = text.parse().map_err(|_| format!("{text:?} is no number"))?;
            }
            "--wav" => {
                let path = value()?;
                return std::fs::write(&path, sound::wav()).map_err(|e| format!("{path}: {e}"));
            }
            "-h" | "--help" => {
                print!("{USAGE}");
                return Ok(());
            }
            "-V" | "--version" => {
                println!("five-hundred {}", env!("CARGO_PKG_VERSION"));
                return Ok(());
            }
            other => return Err(format!("unknown option {other:?}, try --help")),
        }
    }
    if !io::stdout().is_terminal() || !io::stdin().is_terminal() {
        return Err("this needs a terminal".into());
    }
    start_log();
    play(&options).map_err(|error| error.to_string())
}

fn start_log() {
    if std::env::var_os("LOG_LEVEL").is_none() {
        return;
    }
    let mut builder = env_logger::Builder::new();
    builder.parse_env("LOG_LEVEL").format_timestamp_millis();
    if io::stderr().is_terminal() {
        // Not over the picture.
        let file = save::folder().and_then(|folder| {
            std::fs::create_dir_all(&folder).ok()?;
            std::fs::File::create(folder.join("five-hundred.log")).ok()
        });
        let Some(file) = file else { return };
        builder.target(env_logger::Target::Pipe(Box::new(file)));
    }
    builder.init();
}

fn play(options: &Options) -> io::Result<()> {
    let mut settings = Settings::load();
    if let Some(pace) = options.pace {
        settings.pace = pace;
    }
    info!("five-hundred {} {settings:?}", env!("CARGO_PKG_VERSION"));
    let sound = options.sound.then(Sound::start);
    let mut app = App::new(settings, options.seed, sound, options.muted);
    let screen = term::Screen::enter()?;
    let mut terminal = Terminal::new(CrosstermBackend::new(io::stdout()))?;
    let mut dirty = true;
    let mut logged = Instant::now();
    while !app.quit && !screen.stopped() {
        dirty |= app.tick();
        if dirty {
            // One picture at a time, for terminals that know how.
            io::stdout().write_all(b"\x1b[?2026h")?;
            terminal.draw(|frame| {
                let area = frame.area();
                app.size = (area.width, area.height);
                screen::draw(&app, frame.buffer_mut(), options.colors);
            })?;
            io::stdout().write_all(b"\x1b[?2026l")?;
            io::stdout().flush()?;
            dirty = false;
        }
        if logged.elapsed() >= Duration::from_secs(1) {
            logged = Instant::now();
            app.log();
        }
        let end = Instant::now() + app.next_look().min(Duration::from_secs(1));
        if !term::wait(end)? {
            continue;
        }
        match event::read()? {
            Event::Key(key) if key.kind != KeyEventKind::Release => {
                debug!("input {key:?}");
                app.key(key);
                app.log();
            }
            Event::Resize(cols, rows) => debug!("window {cols}x{rows}"),
            _ => continue,
        }
        dirty = true;
    }
    Ok(())
}
