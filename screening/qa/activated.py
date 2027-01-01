"""Linux only. Test the inherited listener and seccomp on ephemeral loopback sockets."""
import datetime as dt
import os
from pathlib import Path
import pty
import socket
import struct
import subprocess as sp
import tempfile
import termios
import fcntl
import json
import sys

def run(root, binary, web):
    state = root / ("https" if web else "ssh")
    state.mkdir()
    key = state / "key"
    cert = state / "cert"
    if web:
        sp.run(["openssl", "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-subj",
                "/CN=127.0.0.1", "-addext", "subjectAltName=IP:127.0.0.1", "-days", "1",
                "-keyout", key, "-out", cert], check=True, capture_output=True)
    else:
        sp.run(["ssh-keygen", "-q", "-t", "ed25519", "-N", "", "-f", key], check=True)
    until = dt.datetime.now(dt.timezone.utc) + dt.timedelta(minutes=2)
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        sock.listen()
        port = sock.getsockname()[1]
        args = [binary, "-listen", "systemd", "-state", state, "-key", key, "-until", until.isoformat()]
        if web:
            args.extend(["-cert", cert, "-curl-only"])
        # Give the child the same inherited FD and environment as systemd.
        wrapper = 'import os,sys;os.dup2(int(sys.argv[1]),3,inheritable=True);os.environ.update(LISTEN_PID=str(os.getpid()),LISTEN_FDS="1");os.execv(sys.argv[2],sys.argv[2:])'
        server = sp.Popen([sys.executable, "-c", wrapper, str(sock.fileno()), *args],
                          pass_fds=(sock.fileno(),), stdout=sp.PIPE, stderr=sp.PIPE)
    try:
        assert b"lockdown_active" in server.stderr.readline()
        if web:
            cmd = ["curl", "-q", "--noproxy", "*", "--cacert", cert, "-fsSN",
                   "--max-time", "85", f"https://127.0.0.1:{port}/curl"]
            output = sp.check_output(cmd, timeout=90)
        else:
            known = state / "hosts"
            known.write_text(f"[127.0.0.1]:{port} " + (state / "key.pub").read_text())
            cmd = ["ssh", "-F", "/dev/null", "-tt", "-oBatchMode=yes", "-oStrictHostKeyChecking=yes",
                   f"-oUserKnownHostsFile={known}", "-oPreferredAuthentications=none", "-p", str(port),
                   "2027@127.0.0.1"]
            master, slave = pty.openpty()
            try:
                fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 24, 80, 0, 0))
                output = sp.check_output(cmd, stdin=slave, env=dict(os.environ, TERM="xterm-256color"), timeout=90)
            finally:
                os.close(master)
                os.close(slave)
        assert b"+ year = 2027" in output and output.endswith(b"\x1b[?25h\r\n")
    finally:
        server.terminate()
        logs, err = server.communicate(timeout=5)
        assert server.returncode == 0, (server.returncode, err)
    assert json.loads(logs.splitlines()[-1])["event"] == "completed"
    print(state.name, "inherited socket and lockdown OK", flush=True)

if __name__ == "__main__":
    from concurrent.futures import ThreadPoolExecutor
    with tempfile.TemporaryDirectory() as tmp, ThreadPoolExecutor(2) as pool:
        futures = [pool.submit(run, Path(tmp), Path(sys.argv[1]).resolve(), flag) for flag in [True, False]]
        for job in futures:
            job.result()
