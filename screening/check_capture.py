"""Check trusted local smoke-test captures with a private tmux server."""

from pathlib import Path
import subprocess
import sys
import tempfile

folder = Path(sys.argv[1])
assert (folder / "curl.ansi").read_bytes() == (
    folder / "xterm-256color.ansi"
).read_bytes()
sizes = [
    ("xterm-256color", 80, 24),
    ("ascii", 80, 24),
    ("tmux-256color", 80, 27),
    ("xterm-ghostty", 120, 40),
    ("screen-256color", 80, 25),
    ("linux", 200, 68),
    ("vt100", 80, 30),
    ("curl", 80, 27),
    ("curl", 80, 24),
]
with tempfile.TemporaryDirectory() as td:

    def mux(*args):
        return subprocess.check_output(
            ["tmux", "-u", "-S", td + "/test", "-f", "/dev/null", *args],
            text=True,
            timeout=10,
            cwd=td,
        )

    mux("new-session", "-d", "-x", "80", "-y", "24", "sleep 120")
    try:
        mux("set", "status", "off")
        for wide in (False, True):
            if wide:
                for i, r in enumerate(
                    ["U+2500-U+257F=2", "U+25CF=2", "U+2026=2", "U+00B7=2"]
                ):
                    mux("set", "-s", f"codepoint-widths[{i}]", r)
            for term, w, h in sizes:
                data = (folder / (term + ".ansi")).read_bytes()
                # Replay only the last full repaint after the live resize.
                (Path(td) / "frame").write_bytes(
                    b"\x1b[2J" + data.rsplit(b"\x1b[2J", 1)[-1]
                )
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
                (folder / f"{term}-{h}-wide{int(wide)}.txt").write_text(out)
                if term == "ascii":
                    assert all(
                        token in out
                        for token in (
                            "Happy New Year!",
                            "gapul",
                            "33m 46s",
                            '+ branch = "Sheep"',
                            "+ year = 2027",
                            "JST",
                        )
                    ), out
                    continue
                missing = [
                    s
                    for s in [
                        "あけましておめでとうございます。",
                        "33m 46s",
                        '+ branch = "未"',
                        "- year = 2026",
                        "+ year = 2027",
                        "by gapul",
                        "JST",
                    ]
                    if s not in out
                ]
                if missing:
                    print(term, h, wide, "missing", missing)
                    raise AssertionError((term, h, wide, missing))
    finally:
        mux("kill-server")
