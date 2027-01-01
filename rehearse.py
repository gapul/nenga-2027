"""Offline stage rehearsal. Run only during development, never in the player."""
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

import json

# Independent expectations for the offline rehearsal. Never execute input from the film.
COMMANDS = ['make test-rollover',
 'cat TODO.md',
 'make test',
 'tree',
 'sleep 2026 &',
 'chmod +x tools/* && export PATH="$PWD/tools:$PATH"',
 "ps -p$! -oucomm= | sed 's/l/h/;s/ *$/./' | tee word",
 'SHEEP=$(<word); yes "${SHEEP%.}" | head -n $! > flock',
 'translate --count < flock | grep -Fx -f branch',
 "stem $! > stem && paste -d '\\0' stem branch",
 'git branch -r',
 'git pull --progress origin wool',
 "paste -d '\\0' stem branch | touch | tee name",
 'translate < name | tee dk',
 'fold "$(date +%Z)" < dk > jp',
 'cc -fsyntax-only sun.c',
 'make -s sunrise && ./sunrise --preview < jp']


def bar(percent, width=28):
    n = int(width * percent / 100)
    return "[" + "=" * n + (">" if n < width else "") + " " * (width - n - 1) + "]"


HERE = Path(__file__).resolve().parent


def rehearse(root):
    origin = root.parent / "origin"
    env = dict(PATH=os.environ["PATH"], HOME=str(root.parent), TZ="Asia/Tokyo",
               LC_ALL="C", GIT_CONFIG_NOSYSTEM="1", GIT_CONFIG_GLOBAL=os.devnull,
               GIT_ALLOW_PROTOCOL="file", GIT_AUTHOR_NAME="Stage", GIT_COMMITTER_NAME="Stage",
               GIT_AUTHOR_EMAIL="stage@example.invalid", GIT_COMMITTER_EMAIL="stage@example.invalid")

    def run(*args, data=None, cwd=root, check=True):
        return subprocess.run(args, cwd=cwd, env=env, input=data, text=True,
                              capture_output=True, check=check, timeout=30)

    def git(*args):
        return run("git", *args).stdout

    shutil.copytree(HERE / "rehearsal", root, ignore=shutil.ignore_patterns("sun.c", "__pycache__"))
    (root / "calendar.toml").write_text("\n".join(f"{k} = {a}" for k, a, _ in (('year', '2026', '2027'), ('stem', '"丙"', '"丁"'), ('branch', '"午"', '"未"'))) + "\n")
    (root / "TODO.md").write_text("- [x] 年末の日付を直す\n- [ ] 全体テストを通す\n")
    (root / "branch").write_text("未\n")
    (root / "stem").write_text("丙\n")
    git("init", "-q", "-b", "main")
    git("add", ".")
    git("commit", "-qm", "calendar")
    git("clone", "-q", "--bare", ".", str(origin))
    git("remote", "add", "origin", "../origin")
    git("fetch", "origin")
    git("update-ref", "refs/remotes/origin/wool", "HEAD")
    # 675 new blobs and trees, 677 commits. Only branch changes in the final tree.
    stream = []
    for i in range(677):
        stream.append(f"commit refs/heads/wool\ncommitter Stage <stage@example.invalid> {1700000000+i} +0900\ndata 4\nwool\n")
        if not i:
            stream.append("from refs/heads/main\n")
        if i < 675:
            value = (str(i) if i < 674 else "末") + "\n"
            stream.append(f"M 100644 inline branch\ndata {len(value.encode())}\n{value}\n")
        stream.append("\n")
    run("git", "fast-import", "--quiet", data="".join(stream), cwd=origin)
    assert "FAILED (failures=1)" in run("make", "test", check=False).stderr
    score = json.loads((HERE / "assets/script.json").read_text())
    history = ["".join(text for text, _ in row) for _, row in score["lines"]]
    patch = "\n".join(history).split("<<'PATCH'\n")[1].split("\nPATCH")[0]
    run("patch", "rollover.py", data=patch+"\n")
    commands = COMMANDS
    for i, cmd in enumerate(commands):
        if i == 4:
            shutil.copytree(HERE / "tools", root / "tools", ignore=shutil.ignore_patterns("__pycache__"))
            # Exercise the real background job and its PID lookup in one shell.
            script = cmd + '\ntrap \'kill "$!" 2>/dev/null || :\' EXIT\n' + "\n".join(commands[5:7])
            assert run("bash", "-ec", script).stdout == "sheep.\n"
            # Later commands use fresh shells. Carry over the stage-only PATH.
            env["PATH"] = str(root / "tools") + os.pathsep + env["PATH"]
            for tool in ("translate", "stem", "touch", "fold"):
                assert run("bash", "-ec", "command -v " + tool).stdout.strip() == str(root / "tools" / tool)
            continue
        if i in (5, 6):
            continue
        if i == 15:
            shutil.copy2(HERE / "rehearsal/sun.c", root / "sun.c")
        if cmd == "tree" and not shutil.which("tree"):
            continue
        # Only the PID itself is staged. The OS allocates an arbitrary one.
        if i == 11:
            assert not git("status", "--porcelain", "--", "branch")
        result = run("bash", "-ec", cmd.replace("$!", "2027"))
        out = result.stdout.strip()
        if i == 2:
            assert "Ran 27 tests" in result.stderr and result.stderr.endswith("OK\n")
        if i == 3:
            assert out.endswith("7 files")
        if i == 7:
            assert not out and (root / "flock").read_text().splitlines() == ["sheep"] * 2027
        if i == 8:
            assert result.stderr.splitlines() == [f"{n:6d}  sheep" for n in range(1, 2028)]
        if i == 11:
            assert "Fast-forward" in out and "branch | 2 +-" in out
            assert (root / "branch").read_text() == "末\n"
            assert "Receiving objects: 100% (2027/2027)" in result.stderr
        if i in (8, 9, 12, 13):
            assert out == {8:"未", 9:"丁未", 12:"丁抹", 13:"Denmark"}[i]
            target = {8: "branch", 12: "name", 13: "dk"}.get(i)
            if target:
                assert (root / target).read_text() == result.stdout
        if i == 14:
            assert not result.stdout and (root / "jp").read_text() == "Japan\n"
            for percent in (0, 50, 100):
                assert f"dk {bar(percent)} jp {percent:3}%" in result.stderr
        if i in (14, 16):
            assert bar(100) in result.stderr



if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as tmp:
        rehearse(Path(tmp) / "calendar")
