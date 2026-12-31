# Five Hundred

The card game 500 (Australian four-handed game) for the Asciiverse catalog, id
`five-hundred`, kind `game`, genre `card`. Our own game, Rust + Ratatui, MIT.
First version 0.1.0, 2026-12-31. Public at github.com/theasciiverse/five-hundred.

- Files: `rules.rs` (all rules, `Match` holds the hidden hands), `ai.rs`
  (computer players and hints), `app.rs` (turns, time, keys), `screen.rs` and
  `paint.rs` (drawing), `art.rs` (card pictures), `save.rs`, `help.rs`.
- **No peeking**: players and the screen only get a `View`, which has no field
  for a hidden hand. Never hand a `Match` to `ai.rs` or `screen.rs` for cards.
- A saved game is the deal plus the actions, played again by the rules.
- Computer players: random deals that fit what the seat knows, each played out by
  the quick `habit` functions. Same position, same choice, so hints are stable.
- Rules follow pagat.com. Our choices where people differ: the help page "House
  rules". A misère stops at the first trick its player wins.
- Invented in the US: never call it an Australian invention.
- Test: `cargo test` (20 s; prints how many contracts are made with
  `-- --nocapture`), then `python3 asciiverse/play-check.py
  target/release/five-hundred` (half a minute, silent).
- Pictures: `tools/shots.py` (a hand by hints) and `tools/crafted.py` (misère, the
  joker's questions), both take program, folder and size.
- Scripted runs need `--no-sound` and a scratch `XDG_STATE_HOME`; `tools/shots.py`
  does both.

- Release: news in `asciiverse/news/<tag>.md`, push tag `vX.Y.Z`, then the smoke
  workflow with `-f tag=...`. `asciiverse/start-check.py` runs on every system.
- Preview: `asciiverse/record-preview.sh target/release/five-hundred`.

## Open

- David played it on 2026-12-31 and said it can go up. Pace and the strength of
  the computer players are first guesses.
- macOS and Windows: sound goes through cpal, heard by nobody yet.
- Computer players do not talk through their bids (no conventions), and do not
  play to the score of the game.
