"""Full-length loopback test with the system OpenSSH client."""
import datetime
import fcntl
import json
import os
from pathlib import Path
import pty
import struct
import subprocess as sp
import tempfile
import termios
import time

from qa.binary import build_player

with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    key = root / "host"
    binary = build_player()
    sp.run(["ssh-keygen", "-q", "-t", "ed25519", "-N", "", "-f", key], check=True)
    until = datetime.datetime.now(datetime.timezone.utc) + datetime.timedelta(minutes=2)
    server = sp.Popen([binary, "-listen", "127.0.0.1:0", "-key", key,
                       "-state", root, "-until", until.isoformat()], stdout=sp.PIPE, stderr=sp.PIPE)
    try:
        line = server.stderr.readline().decode()
        assert line.startswith("listening 127.0.0.1:"), line
        port = line.split()[1].split(":")[-1]
        hosts = root / "known_hosts"
        hosts.write_text(f"[127.0.0.1]:{port} " + key.with_suffix(".pub").read_text())
        ssh = ["ssh", "-F", "/dev/null", "-oBatchMode=yes", "-oStrictHostKeyChecking=yes",
               f"-oUserKnownHostsFile={hosts}", "-oPreferredAuthentications=none", "-p", port]
        dest = "2027@127.0.0.1"
        for args in [["wrong@127.0.0.1"], ["-T", dest, "true"], ["-s", dest, "sftp"],
                     ["-W", "127.0.0.1:1", dest]]:
            check = sp.run(ssh + args, capture_output=True, timeout=10, stdin=sp.DEVNULL)
            assert check.returncode and not check.stdout, check
        master, slave = pty.openpty()
        fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 27, 80, 0, 0))
        with sp.Popen(ssh + ["-tt", dest], env=dict(os.environ, TERM="xterm-256color"), stdin=slave, stdout=sp.PIPE, stderr=sp.PIPE) as client:
            time.sleep(1)
            os.write(master, b"ignore_this_input\n")
            out, err = client.communicate(timeout=80)
            assert client.returncode == 0 and b"+ year = 2027" in out, (err, out[-100:])
            assert b"ignore_this_input" not in out and out.endswith(b"\x1b[?25h\r\n")
        os.close(master)
        os.close(slave)
    finally:
        server.terminate()
        logs, errors = server.communicate(timeout=5)
    assert b"127.0.0.1" not in logs and b"ignore_this_input" not in logs
    events = list(map(json.loads, logs.splitlines()))
    assert [e["event"] for e in events] == ["rejected"] * 4 + ["start", "completed"], events
    assert events[-1]["frames"] == 853
    print(events[-1])
