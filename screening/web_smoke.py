"""Verify local TLS, curl streaming and (optionally) a dedicated headless browser."""
import datetime
import json
import os
from pathlib import Path
import subprocess as sp
import tempfile

from qa.binary import build_player

with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    key, cert = root / "key", root / "cert"
    binary = build_player()
    sp.run(["openssl", "req", "-x509", "-newkey", "rsa:2048",
            "-nodes", "-subj", "/CN=127.0.0.1", "-addext", "subjectAltName=IP:127.0.0.1",
            "-days", "1", "-keyout", key, "-out", cert], check=True)
    until = datetime.datetime.now(datetime.timezone.utc) + datetime.timedelta(minutes=2)
    server = sp.Popen([binary, "-listen", "127.0.0.1:0", "-key", key, "-cert", cert,
                       "-state", root, "-until", until.isoformat()], stdout=sp.PIPE, stderr=sp.PIPE)
    try:
        line = server.stderr.readline().decode()
        assert line.startswith("https 127.0.0.1:"), line
        url = "https://" + line.split()[1]
        curl = ["curl", "-q", "--noproxy", "*", "--cacert", cert, "-fsSN", "--max-time", "80"]
        with sp.Popen(curl + [url + "/curl"], stdout=sp.PIPE) as client:
            assert client.stdout.read(4) == b"\x1b[2J"
            browser = None
            if os.environ.get("BROWSER_TEST"):
                browser = sp.Popen(["node", "browser_test.cjs", url])
            page = sp.check_output(curl + ["-i", url + "/"])
            assert b"Content-Security-Policy:" in page and b"data-film=" in page
            out = client.stdout.read()
            if os.environ.get("NENGA_CAPTURE"):
                (Path(os.environ["NENGA_CAPTURE"]) / "curl.ansi").write_bytes(b"\x1b[2J" + out)
            assert client.wait() == 0 and b"+ year = 2027" in out and out.endswith(b"\x1b[?25h\r\n")
            if browser:
                assert browser.wait(timeout=20) == 0
    finally:
        server.terminate()
        logs, errors = server.communicate(timeout=5)
    assert b"127.0.0.1" not in logs
    events = list(map(json.loads, logs.splitlines()))
    print(events)
    assert any(e["event"] == "completed" and e["elapsed_ms"] >= 70900 for e in events)
