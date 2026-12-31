#!/usr/bin/env python3
"""Plays the finished program in a pseudo terminal and checks what a person
would notice: a whole game by its own hints, saving and coming back, sizes,
colors, and how it leaves the terminal. Silent; about a minute.

usage: python3 asciiverse/play-check.py target/release/five-hundred
"""
import os, pathlib, re, signal, sys, tempfile, time

sys.path.insert(0, str(pathlib.Path(__file__).parent.parent / "tools"))
from shots import Run

program = str(pathlib.Path(sys.argv[1]).resolve())
failed = 0


def check(name, good, more=""):
    global failed
    failed += not good
    print("ok  " if good else "FAIL", name, more if not good else "", flush=True)


def left_well(name, run):
    ended = run.end()
    tail = bytes(run.out[-400:])
    check(f"{name}: ends with code 0", ended and run.code == 0, run.code)
    check(f"{name}: cursor, line wrap and screen are back",
          all(code in tail for code in (b"\x1b[?25h", b"\x1b[?7h", b"\x1b[?1049l")), tail)


def whole_game():
    run = Run(program, ["--seed", "3", "--pace", "instant"])
    run.read(0.3)
    run.key("\r", 0.3)
    hands, over, end = 0, False, time.time() + 80
    while time.time() < end and not over:
        page, stage, phase = run.state()
        if stage == "Yours":
            run.key("h", 0.05)
            run.read(0.15)
            run.key("\r", 0.05)
        elif stage == "Result":
            hands += 1
            over = "the menu" in run.words()
            run.key("\r", 0.1)
        run.out = run.out[-60000:]
        run.key("z", 0.02)
    log = run.text()
    check("a whole game is played", over, f"{hands} hands")
    check("nothing was refused and nothing went wrong", "refused" not in log and "WARN" not in log)
    saved = pathlib.Path(run.scratch.name) / "five-hundred" / "game.txt"
    check("a finished game is not kept", not saved.exists())
    print(f"     {hands} hands,", len(re.findall("Play\\(", log)), "cards")
    run.key("q", 0)
    left_well("q in the menu", run)


def save_and_return():
    with tempfile.TemporaryDirectory() as state:
        run = Run(program, ["--seed", "7", "--pace", "quick"], state=state)
        run.read(0.3)
        run.key("\r", 1.5)
        run.key("p", 3)
        before = [line for line in run.text().splitlines() if "state:" in line][-1]
        hand = re.search(r"hand Some\((\{.*?\})\)", before).group(1)
        os.close(run.fd)  # The window is closed.
        stop, gone = time.time() + 3, False
        while not gone and time.time() < stop:
            time.sleep(0.05)
            gone = os.waitpid(run.pid, os.WNOHANG)[0] != 0
        check("a closed terminal ends it", gone)
        if not gone:
            os.kill(run.pid, signal.SIGKILL)
        run = Run(program, ["--pace", "slow"], state=state)
        run.read(0.3)
        check("the menu offers the game", "Back to the table" in run.words())
        run.key("\x1b[B\r", 0.2)
        check("a new game asks first", "gives up the game" in run.words(), run.words())
        run.key("\x1b[A\r", 0.3)
        run.key("z", 0.1)
        after = [line for line in run.text().splitlines() if "state:" in line][-1]
        check("the same hand is back", hand in after, (hand, after))
        run.key("?", 0.2)
        check("help opens over the table", "Start here" in run.words())
        run.key("q", 0.2)
        run.key("f", 0.2)
        check("the pace changes", "pace normal" in run.words())
        run.key("q", 0.2)
        check("q goes to the menu first", "Back to the table" in run.words())
        run.key("q", 0)
        left_well("q twice", run)
        # A damaged file is no game, and no crash.
        (pathlib.Path(state) / "five-hundred" / "game.txt").write_text("five-hundred 1\ndeal 1 2 3\n")
        run = Run(program, state=state)
        run.read(0.4)
        check("a damaged game is ignored", "New game" in run.words() and "Back to" not in run.words())
        run.key("\x03", 0)
        left_well("Ctrl-C", run)


def windows_and_colors():
    run = Run(program, ["--seed", "7", "--pace", "instant"])
    run.read(0.3)
    run.key("\r", 0.5)
    for cols, rows in ((160, 50), (40, 10), (1, 1), (300, 90), (100, 30), (80, 24)):
        run.out = bytearray()
        run.size(cols, rows, 0.5)
        places = [tuple(map(int, p)) for p in re.findall(rb"\x1b\[(\d+);(\d+)H", run.out)]
        half = places[len(places) // 2:]
        check(f"window {cols}x{rows}", bool(half) and all(r <= rows and c <= cols for r, c in half))
    check("the table is whole again", "What will you bid?" in run.words())
    run.out = bytearray()
    check("a waiting table sends nothing", run.read(1.5) == 0)
    run.key("2", 0.1)
    run.key("\x1b[A\x1b[D\r", 0.2)
    run.key("\x03", 0)
    left_well("Ctrl-C at the table", run)
    for name, env, wanted in (
        ("256 colors", {"COLORTERM": ""}, lambda out: b"8;5;" in out and b"8;2;" not in out),
        ("NO_COLOR", {"NO_COLOR": "1"}, lambda out: b"8;5;" not in out and b"8;2;" not in out and "♡".encode() in out),
    ):
        run = Run(program, ["--pace", "instant"], env=env)
        run.read(0.3)
        run.key("\r", 0.5)
        check(name, wanted(bytes(run.out)))
        run.key("\x03", 0)
        left_well(name, run)
    for name, sig in (("TERM", signal.SIGTERM), ("INT", signal.SIGINT), ("HUP", signal.SIGHUP)):
        run = Run(program)
        run.read(0.4)
        os.kill(run.pid, sig)
        left_well(f"signal {name}", run)


save_and_return()
windows_and_colors()
whole_game()
sys.exit(failed > 0)
