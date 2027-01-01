"""Local real-time OpenSSH playback matrix. Never contacts a remote host.

Set NENGA_SHAPES=1 with NENGA_CAPTURE pointing to an empty directory for
aspect-ratio tests and tmux inspection of the resulting SSH streams.
"""

from concurrent.futures import ThreadPoolExecutor
import datetime, fcntl, json, os, pty, signal, struct, subprocess as sp, sys, tempfile, termios, time
from pathlib import Path

from qa.binary import build_player


def resize(fd, w, h):
    fcntl.ioctl(fd, termios.TIOCSWINSZ, struct.pack("HHHH", h, w, 0, 0))


def play(case):
    ssh, term, w, h, change = case
    user = term if term in ("ascii", "plain") else "2027"
    label = f"{term}-{w}x{h}" if shapes else term
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        deadline = datetime.datetime.now(datetime.timezone.utc) + datetime.timedelta(
            minutes=2
        )
        server = sp.Popen(
            [
                binary,
                "-listen",
                "127.0.0.1:0",
                "-key",
                key,
                "-state",
                root,
                "-until",
                deadline.isoformat(),
            ],
            stdout=sp.PIPE,
            stderr=sp.PIPE,
        )
        master, slave = pty.openpty()
        try:
            line = server.stderr.readline().decode()
            assert line.startswith("listening 127.0.0.1:"), line
            port = line.split()[1].split(":")[-1]
            hosts = root / "hosts"
            hosts.write_text(
                f"[127.0.0.1]:{port} " + key.with_suffix(".pub").read_text()
            )
            resize(slave, w, h)
            with tempfile.TemporaryFile() as output:
                proc = sp.Popen(
                    [
                        ssh,
                        "-F",
                        "/dev/null",
                        "-tt",
                        "-oBatchMode=yes",
                        "-oStrictHostKeyChecking=yes",
                        f"-oUserKnownHostsFile={hosts}",
                        "-oPreferredAuthentications=none",
                        "-p",
                        port,
                        f"{user}@127.0.0.1",
                    ],
                    env=dict(os.environ, TERM=term if user == "2027" else "xterm"),
                    stdin=slave,
                    stdout=output,
                    stderr=sp.PIPE,
                )
                if change:
                    for delay, cols, rows in [
                        (2, 79, 23),
                        (1, 80, 24),
                        (21, 132, 43),
                        (16, 80, 28),
                        (26, 80, 25),
                    ]:
                        time.sleep(delay)
                        resize(slave, cols, rows)
                        proc.send_signal(signal.SIGWINCH)
                _, err = proc.communicate(timeout=80)
                output.seek(0)
                data = output.read()
        finally:
            os.close(master)
            os.close(slave)
            server.terminate()
            logs, _ = server.communicate(timeout=5)
        event = json.loads(logs.splitlines()[-1])
        if term in ("dumb", "plain"):
            assert proc.returncode == 0 and event["event"] == "static", (
                proc.returncode,
                err,
                event,
            )
            assert (
                data.isascii()
                and b"\x1b" not in data
                and b"Happy New Year 2027!" in data
            )
            return label, "static", len(data)
        if w < 80 or h < 24:
            assert (
                proc.returncode == 1
                and data == b"Use a terminal of at least 80 x 24.\r\n"
            ), (term, data[:100], err)
            return label, "size warning"
        assert proc.returncode == 0 and data.endswith(b"\x1b[?25h\r\n"), (
            term,
            err,
            event,
        )
        if user == "ascii":
            assert data.isascii() and b"Happy New Year" in data and b"gapul" in data
            assert b"38;2;" not in data and b"48;2;" not in data
        else:
            assert all(
                x.encode() in data
                for x in ["+ year = 2027", '+ branch = "未"', "あけまして"]
            ), term
        assert (b"80x24 required" in data) == change
        if change:
            assert data.count(b"\x1b[2J") >= 6 and event["event"] == "partial", event
        else:
            assert event["frames"] == 853 and event["event"] == "completed", event
        if os.environ.get("NENGA_CAPTURE"):
            (Path(os.environ["NENGA_CAPTURE"]) / (label + ".ansi")).write_bytes(data)
        result = label, event["event"], event["frames"], len(data)
        if shapes:
            assert (event["width"], event["height"]) == (min(w, 512), min(h, 256))
            return (*result, event["width"], event["height"])
        return result


def inspect_shapes(folder):
    """Check the final composition at several actual pane sizes."""
    with tempfile.TemporaryDirectory() as td:

        def mux(*args):
            return sp.check_output(
                ["tmux", "-u", "-S", td + "/test", "-f", "/dev/null", *args],
                text=True,
                timeout=10,
                cwd=td,
            )

        mux("new-session", "-d", "-x", "80", "-y", "24", "sleep 120")
        try:
            mux("set", "status", "off")
            for dims in ("80x68", "200x24", "240x80", "512x256", "80x24"):
                w, h = map(int, dims.split("x"))
                data = (folder / f"xterm-256color-{dims}.ansi").read_bytes()
                (Path(td) / "frame").write_bytes(data)
                mux("resize-window", "-x", str(w), "-y", str(h))
                mux(
                    "respawn-pane",
                    "-k",
                    "-c",
                    td,
                    "cat frame; tmux wait-for -S done; sleep 20",
                )
                mux("wait-for", "done")
                out = mux("capture-pane", "-p")
                assert all(
                    s in out
                    for s in (
                        "あけましておめでとうございます。",
                        "33m 46s",
                        '+ branch = "未"',
                        "- year = 2026",
                        "JST",
                    )
                ), dims
                lines = out.splitlines()
                row = next(y for y, line in enumerate(lines) if "┃ Build" in line)
                col = lines[row].index("┃")
                assert col == (min(w, 512) - 80) // 2
                if 30 <= h <= 256:
                    assert row == (h - 30) // 2 + 27 - 1  # closing CRLF scrolls once
                print(f"{dims} Build at {col + 1},{row + 1}", flush=True)
                (folder / f"{dims}.txt").write_text(out)
        finally:
            mux("kill-server")


with tempfile.TemporaryDirectory() as tmp:
    binary = build_player()
    key = Path(tmp) / "host"
    sp.run(["ssh-keygen", "-q", "-t", "ed25519", "-N", "", "-f", key], check=True)
    other = sys.argv[1] if len(sys.argv) > 1 else "ssh"
    shapes = os.environ.get("NENGA_SHAPES") == "1"
    with ThreadPoolExecutor(7) as pool:
        for row in pool.map(
            play,
            [
                ("ssh", "xterm-256color", 40, 100, False),
                ("ssh", "xterm-256color", 120, 20, False),
                ("ssh", "xterm-256color", 80, 68, False),
                (other, "xterm-256color", 200, 24, False),
                (other, "xterm-256color", 240, 80, False),
                (other, "xterm-256color", 512, 256, False),
                ("ssh", "dumb", 80, 24, False),
                ("ssh", "xterm-256color", 80, 24, False),
            ]
            if shapes
            else [
                ("ssh", "xterm", 79, 24, False),
                ("ssh", "plain", 40, 12, False),
                (other, "ascii", 80, 24, False),
                ("ssh", "xterm-256color", 80, 24, False),
                (other, "tmux-256color", 80, 27, False),
                (other, "xterm-ghostty", 120, 40, False),
                ("ssh", "screen-256color", 80, 30, True),
                ("ssh", "vt100", 80, 30, False),
                (other, "linux", 200, 68, False),
            ],
        ):
            print(row, flush=True)

    if shapes and os.environ.get("NENGA_CAPTURE"):
        inspect_shapes(Path(os.environ["NENGA_CAPTURE"]))
