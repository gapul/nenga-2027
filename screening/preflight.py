"""Offline release checks. Emit only fixed labels and booleans for review."""
import datetime as dt
import gzip
import hashlib
import json
from pathlib import Path
import re
import subprocess
import sys

ROOT = Path(__file__).resolve().parent
RECORD = "verification-2027-01-01.json"
JST = dt.timezone(dt.timedelta(hours=9))
CLOSE = dt.datetime(2027, 1, 8, tzinfo=JST)


def settings_ok(data, now, budget):
    lines = data.splitlines()
    if len(lines) != 2 or len(set(lines)) != 2:
        return False
    return set(lines) == {f"END_AT={CLOSE.isoformat()}", f"BUDGET={budget}"} and now < CLOSE


REQUIRED = (
    "Cargo.toml", "Cargo.lock", "src/main.rs", "src/bin/screening-notify.rs",
    "assets/pictures.gz", "assets/script.json", "assets/score.json",
    "player.template.html", "first-dream-2027.html", "screening/2027.html",
    "screening/player.js", "screening/frames.json.gz", "screening/deploy/verify-screening",
    "examples/worker_streams.rs", "screening/deploy/worker/stream.mjs", "screening/deploy/worker/stage.sh",
    "screening/deploy/worker/info.mjs", "screening/deploy/worker/gate.mjs", "screening/deploy/worker/player.js", "screening/deploy/worker/style.css",
    "screening/deploy/worker/sheep.svg", "screening/deploy/worker/sunrise.png",
    "screening/deploy/worker/dots.woff", "screening/deploy/worker/wrangler.jsonc",
    "screening/deploy/worker/wrangler.public.jsonc",
    "screening/deploy/worker/public/index.html", "screening/deploy/worker/public/_headers",
)


def matches_record(root, checksums):
    # Record paths relative to the Cargo project. Never open filenames supplied by a report.
    project = root.parent
    deploy = root / "deploy"
    public = deploy / "worker/public"
    paths = {project / name for name in REQUIRED}
    try:
        if any(p.is_symlink() for p in (root, deploy, deploy / "worker", public,
                                        project / "src", project / "assets", project / ".cargo")):
            return False
        for p in (project / "src").rglob("*"):
            if p.is_symlink():
                return False
            if not p.is_dir():
                paths.add(p)
        paths.update((project / "assets").iterdir())
        if {p.name for p in public.iterdir()} != {"index.html", "_headers"}:
            return False
        paths.update(p for p in deploy.iterdir()
                     if p.suffix in {".service", ".socket", ".env", ".conf", ".rules", ".sh"})
        for name in ("build.rs", ".cargo/config", ".cargo/config.toml"):
            p = project / name
            if p.exists() or p.is_symlink():
                paths.add(p)
        if any(p.is_symlink() or not p.is_file() for p in paths):
            return False
        return {str(p.relative_to(project)): hashlib.sha256(p.read_bytes()).hexdigest()
                for p in paths} == checksums
    except OSError:
        return False


def edition(frames):
    # These are story cues, not a substitute for reviewing the rendered movie.
    plain = [re.sub(r"\x1b\[[0-9;]*[Km]", "", "\n".join(rows)) for rows in frames]
    start = next((i for i, f in enumerate(plain) if re.search(
        r"(?m)^  [$❯] translate --count < flock \| grep -Fx -f branch$", f)), len(plain))
    translated = any(re.search(r"(?m)^ +2027  sheep\n  未$", f) for f in plain[start:])
    ending = plain[-1] if plain else ""
    inline = all(s in ending for s in ("Edited calendar.toml", "- year = 2026", "+ year = 2027",
                                       '- stem = "丙"', '+ stem = "丁"', '- branch = "午"', '+ branch = "未"'))
    old = any("uniq -c" in f or "git diff" in f for f in plain)
    return {"translation": translated, "inline_edit": inline, "old_commands_absent": not old}


def main():
    now = dt.datetime.now(JST)
    report = {}
    for name, limit in (("screening", 400000000), ("screening-web", 300000000), ("screening-hint", 10000000)):
        data = (ROOT / "deploy" / (name + ".env")).read_text()
        report[name] = settings_ok(data, now, limit)
    record = json.loads((ROOT / RECORD).read_text())
    report["vm_inputs_match"] = matches_record(ROOT, record["checksums"])
    report["web_matches_embedded"] = False
    if report["vm_inputs_match"]:
        html = subprocess.check_output(
            ["cargo", "run", "--quiet", "--locked", "--offline", "--bin", "nenga", "--", "--html"],
            cwd=ROOT.parent, stderr=subprocess.DEVNULL, timeout=180)
        report["web_matches_embedded"] = html == (ROOT / "2027.html").read_bytes()
        with gzip.open(ROOT / "frames.json.gz", "rt", encoding="utf-8") as f:
            report.update(edition(json.load(f)))
    print(json.dumps({"result": "REVIEW" if all(report.values()) else "HOLD",
                      "checks": report}, indent=2))
    return 0 if all(report.values()) else 1


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (OSError, EOFError, ValueError, KeyError, TypeError, subprocess.SubprocessError):
        print('{"result":"HOLD","error":"incomplete_check"}')
        sys.exit(2)
