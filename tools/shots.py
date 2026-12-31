#!/usr/bin/env python3
"""Plays the game by its own hints in a pseudo terminal and draws pictures.

usage: python3 tools/shots.py <program> <folder> <cols>x<rows> [options ...]

Makes no sound and keeps its files in a scratch folder. Pictures: the menu, the
auction, the kitty, a trick, the end of a hand, help and settings.
"""
import fcntl, os, pathlib, pty, re, select, struct, subprocess, sys, tempfile, termios, time

sys.path.insert(0, str(pathlib.Path(__file__).parent))


class Run:
    def __init__(self, program, args=(), cols=80, rows=24, env=None, state=None):
        self.cols, self.rows = cols, rows
        self.log = tempfile.TemporaryFile()
        self.scratch = tempfile.TemporaryDirectory()
        self.pid, self.fd = pty.fork()
        if self.pid == 0:
            fcntl.ioctl(0, termios.TIOCSWINSZ, struct.pack("HHHH", rows, cols, 0, 0))
            os.dup2(self.log.fileno(), 2)
            os.environ.pop("NO_COLOR", None)
            os.environ.update({"TERM": "xterm-256color", "COLORTERM": "truecolor", "LOG_LEVEL": "debug",
                               "XDG_STATE_HOME": state or self.scratch.name})
            os.environ.update(env or {})
            os.execv(program, [program, "--no-sound", *args])
        self.out, self.code = bytearray(), None

    def read(self, seconds):
        end, got = time.time() + seconds, 0
        while (left := end - time.time()) > 0:
            if select.select([self.fd], [], [], left)[0]:
                try:
                    data = os.read(self.fd, 1 << 20)
                except OSError:
                    break
                if not data:
                    break
                got += len(data)
                self.out += data
        return got

    def key(self, text, wait=0.08):
        os.write(self.fd, text.encode())
        return self.read(wait)

    def size(self, cols, rows, wait=0.3):
        self.cols, self.rows = cols, rows
        fcntl.ioctl(self.fd, termios.TIOCSWINSZ, struct.pack("HHHH", rows, cols, 0, 0))
        return self.read(wait)

    def text(self):
        # Not by seek: the program writes at the place this file handle has.
        with open(f"/proc/self/fd/{self.log.fileno()}", encoding="utf-8") as log:
            return log.read()

    def state(self):
        """Stage and phase after the last event in the log."""
        lines = [line for line in self.text().splitlines() if "state:" in line]
        found = lines and re.search(r"page (.+?) stage (.+?) pace .*? phase (\S+) hand", lines[-1])
        return found.groups() if found else ("", "", "")

    def shown(self):
        import picture
        return picture.screen(self.out.decode("utf-8", "replace"), self.cols, self.rows)

    def words(self):
        return "\n".join("".join(cell[0] for cell in row) for row in self.shown())

    def picture(self, path):
        import picture
        picture.draw(self.shown()).save(path)

    def end(self, seconds=3):
        stop = time.time() + seconds
        while time.time() < stop:
            self.read(0.05)
            pid, status = os.waitpid(self.pid, os.WNOHANG)
            if pid:
                self.code = os.waitstatus_to_exitcode(status)
                return True
        os.kill(self.pid, 9)
        os.waitpid(self.pid, 0)
        return False


def main():
    program, folder, size, *options = sys.argv[1:]
    folder = pathlib.Path(folder)
    folder.mkdir(parents=True, exist_ok=True)
    cols, rows = map(int, size.split("x"))
    run = Run(program, ["--seed", "7", *options], cols, rows)
    shot = lambda name: run.picture(folder / f"{name}-{size}.png")
    run.read(0.4)
    shot("1-menu")
    run.key("\r")
    seen = set()
    for _ in range(400):
        run.key("z", 0.02)
        page, stage, phase = run.state()
        if stage == "Yours":
            run.key("h", 0.3)
            if phase not in seen:
                seen.add(phase)
                shot("2-" + re.sub(r"\W|Some", "", phase).lower())
            elif phase == "Some(Play)" and "middle" not in seen and run.text().count("Play(") > 12:
                seen.add("middle")
                shot("3-trick")
            time.sleep(0.2)
            run.key("\r", 0.15)
        elif stage == "Result":
            run.read(0.3)
            shot("4-result")
            break
        elif stage == "Rest" and "Rest" not in seen:
            seen.add("Rest")
            shot("3-rest")
        else:
            run.read(0.05)
    run.key("?")
    for page in range(1, 8):
        run.key(str(page))
        shot(f"5-help{page}")
    run.key("q")
    run.key("q")
    run.key("\x1b[B\x1b[B\x1b[B\r")
    shot("6-settings")
    run.key("\x03")
    print("ended" if run.end() else "HANGS", run.code, sorted(seen))


if __name__ == "__main__":
    main()
