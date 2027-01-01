"""Resolve the actual Rust executable, including custom Cargo target directories."""

import json
from pathlib import Path
import subprocess


def build_player():
    result = subprocess.run(
        ["cargo", "build", "--locked", "--bin", "nenga", "--message-format=json-render-diagnostics"],
        cwd=Path(__file__).resolve().parents[2],
        stdout=subprocess.PIPE,
        text=True,
        check=True,
    )
    for line in result.stdout.splitlines():
        item = json.loads(line)
        if (item["reason"] == "compiler-artifact" and item["target"]["name"] == "nenga"
                and item["executable"]):
            return Path(item["executable"])
    raise RuntimeError("cargo did not report a nenga executable")
