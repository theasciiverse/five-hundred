# Five Hundred

The card game 500 as Australia plays it, in the terminal. You sit south with a computer partner across the table, against west and east. Bid for the right to name trumps, take the kitty, win the tricks you promised, and be the first side to make its way to 500 points. Or lose every single trick on purpose: that is misère.

Start it with `./play.sh`. It needs Rust 1.88 or newer to build, and a terminal of 80 by 24 or larger. Cards grow with the window, up to 126 by 42.

Press `?` for the rules and `h` for a hint with a reason.

## Keys

- Arrows and Enter: choose and play a card, or a bid
- `1` to `9`, `0`: play that card at once; in the bid table, go to 6 to 10 tricks
- `p` pass, `h` hint, `t` last trick, `f` pace, `m` sound
- Enter while others play: hurry them along
- `q`: the menu; the game is saved after every card

`--help` lists the options. Settings and the game in progress are in `$XDG_STATE_HOME/five-hundred`, usually `~/.local/state/five-hundred`. `LOG_LEVEL=debug` logs input and state to standard error.

## Rules

43 cards: 5 to ace in black, 4 to ace in red, one joker. The rules follow the Australian game at pagat.com. Where families differ, the help page "House rules" says what this table plays. Misère can be allowed at any time, or switched off, in the settings.

The computer players are given their own cards and what everybody has seen, never the hidden hands. They imagine many ways the unseen cards may lie, and play what does best on average.

## Sources

- [Five Hundred at pagat.com](https://pagat.com/euchre/500.html), by John McLeod: the rules, their variations, "the national card game of Australia", the kookaburra on the joker, invented in the USA, rules copyrighted in 1904
- [500 (card game) at Wikipedia](https://en.wikipedia.org/wiki/500_(card_game)): history, scoring, and bridge taking its place in most of the United States
- [500 at Trickster Cards](https://www.trickstercards.com/home/help/HowToPlay.aspx?game=500): the Australian bidding and the scores, as a check
- [500 at Board Game Arena](https://en.boardgamearena.com/gamepanel?game=fivehundred): the same, and misère only after a bid of seven

## Credits

Code, card pictures, sounds and texts are our own, written with the help of Claude. MIT license. `src/term.rs`, `src/alsa.rs` and `tools/picture.py` come from our own Second Reality. The random numbers use SplitMix64 by Sebastiano Vigna, public domain.
