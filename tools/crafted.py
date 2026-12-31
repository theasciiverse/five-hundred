#!/usr/bin/env python3
"""Saved games of rare situations, for looking at them.

usage: python3 tools/crafted.py <program> <folder> <cols>x<rows> [options ...]
"""
import pathlib, random, sys, tempfile

from shots import Run

SUITS = "SCDH"


def number(name):
    if name == "joker":
        return 44
    rank = "4 5 6 7 8 9 10 J Q K A".split().index(name[1:])
    return SUITS.index(name[0]) * 11 + rank


def deal(south, west=()):
    """The dealer is east, so that south gets the first cards and speaks first."""
    pack = [n for n in range(45) if n not in (0, 11)]
    hands = [[number(c) for c in south.split()], [number(c) for c in west.split()] if west else [], [], []]
    used = sum(hands, [])
    rest = [n for n in pack if n not in used]
    random.Random(4).shuffle(rest)
    for hand in hands:
        while len(hand) < 10:
            hand.append(rest.pop())
    out, start = [], 0
    for batch in (3, 4, 3):
        for hand in hands:
            out += hand[start:start + batch]
        out.append(rest.pop())
        start += batch
    return out, hands


def game(south, actions, west=(), records=()):
    cards, _ = deal(south, west)
    lines = ["five-hundred 1", "misere after-seven", *records, "dealer 3", "deal " + " ".join(map(str, cards)), *actions]
    return "\n".join(lines) + "\n"


LOW = "S5 S7 C5 C7 D4 D6 D8 H4 H6 H8"
HIGH = "joker SA SK SQ CA CK DA DK HA HK"
OLD = ["hand 7/hearts 0 8 200 20", "hand 7/clubs 1 6 40 -160", "hand - 0 0 0 0", "hand 8/- 2 7 -320 30",
       "hand 6/spades 3 10 0 250", "hand misere 1 0 0 250", "hand 9/diamonds 0 9 380 10"]
CASES = {
    "misere-west": (game(HIGH, ["bid 7/-", "bid open", "pass", "pass", "pass"], LOW, OLD), 5),
    "misere-own": (game(LOW, ["bid open", "pass", "pass", "pass"]), 6),
    "joker-own": (game(HIGH, ["bid 10/-", "pass", "pass", "pass"], records=OLD), 2),
}


def main():
    program, folder, size, *options = sys.argv[1:]
    cols, rows = map(int, size.split("x"))
    for name, (text, steps) in CASES.items():
        with tempfile.TemporaryDirectory() as state:
            path = pathlib.Path(state) / "five-hundred"
            path.mkdir()
            (path / "game.txt").write_text(text)
            run = Run(program, ["--seed", "1", "--pace", "quick", *options], cols, rows, state=state)
            run.read(0.3)
            assert "Back to the table" in run.words(), run.words()
            run.key("\r", 0.5)
            for i in range(900):
                run.key("z", 0.05)
                page, stage, phase = run.state()
                if stage == "Result" or stage == "Yours" and steps <= 0:
                    break
                if stage == "Yours":
                    steps -= 1
                    run.key("h", 0.25)
                    if phase == "Some(Joker)":
                        run.picture(f"{folder}/7-{name}-ask-{size}.png")
                    run.key("\r", 0.1)
            if name == "joker-own" and stage == "Yours" and "Joker" not in phase:
                # Lead the joker: it asks for a suit.
                run.key("1", 0.3)
            run.picture(f"{folder}/7-{name}-{size}.png")
            run.key("\x03")
            print(name, stage, phase, "ended" if run.end() else "HANGS", run.code)


if __name__ == "__main__":
    main()
