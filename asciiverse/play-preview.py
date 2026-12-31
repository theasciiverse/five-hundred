"""Plays Five Hundred for the preview, inside a headless recording: reads the
game's log to see whose turn it is, and presses keys at a pace one can follow."""
import fcntl
import os
import pty
import re
import select
import termios
import time

SECONDS = 45
log_file = "log.txt"
open(log_file, "w").close()
pid, fd = pty.fork()
if pid == 0:
    time.sleep(0.2)  # until the size is set
    os.dup2(os.open(log_file, os.O_WRONLY | os.O_APPEND), 2)
    os.environ["LOG_LEVEL"] = "debug"
    os.execvp("five-hundred", ["five-hundred", "--no-sound", "--seed", "7", "--pace", "quick"])
fcntl.ioctl(fd, termios.TIOCSWINSZ, fcntl.ioctl(1, termios.TIOCGWINSZ, bytes(8)))
start = since = time.monotonic()
seen, step = None, 0
while True:
    if select.select([fd], [], [], 0.005)[0]:
        try:
            data = os.read(fd, 65536)
        except OSError:
            break
        if not data:
            break
        os.write(1, data)
    now = time.monotonic()
    if now - start > SECONDS:
        os.write(fd, b"\x03")
        start = now
        continue
    with open(log_file, encoding="utf-8", errors="replace") as file:
        log = file.read()[-20000:]
    found = re.findall(r"state: page (.+?) stage (.+?) pace .*? phase (\S+) hand", log)
    state = found[-1] if found else ("Menu", "", "")
    if state != seen:
        seen, since, step = state, now, 0
    if state[1] == "Yours" and step == 0 and now - since > 0.8:
        os.write(fd, b"h")
        step, since = 1, now
    elif (state[0] == "Menu" or state[1] in ("Yours", "Result")) and now - since > (2.0 if state[0] == "Menu" else 1.4):
        os.write(fd, b"\r")
        step, since = 0, now
os.waitpid(pid, 0)
