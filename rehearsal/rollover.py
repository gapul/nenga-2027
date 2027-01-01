from pathlib import Path
from types import SimpleNamespace

filename = "calendar.toml"
git = SimpleNamespace(active_branch=SimpleNamespace(name="main"))




stem = Path(filename).stem
branch = git.active_branch.name
def stamp(day):
    # ISO week-year differs from calendar year around Jan 1
    return day.strftime("%G-%m-%d")
