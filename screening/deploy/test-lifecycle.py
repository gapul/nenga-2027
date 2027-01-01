"""Offline unit wiring and stop-hook checks. Real socket activation needs Linux."""

import os
from pathlib import Path
import shlex
import subprocess
import tempfile
import unittest


DEPLOY = Path(__file__).resolve().parent
LOCKS = "/var/lib/screening-locks"


def directives(filename, key):
    lines = (DEPLOY / filename).read_text().splitlines()
    return [line.split("=", 1)[1] for line in lines if line.startswith(key + "=")]


class LifecycleTest(unittest.TestCase):
    def test_activation(self):
        for name in ("screening", "screening-web", "screening-hint"):
            with self.subTest(name=name):
                service = name + ".service"
                socket = name + ".socket"
                marker = f"{LOCKS}/{name}"
                for unit in (service, socket):
                    self.assertEqual(directives(unit, "ConditionPathExists"), ["!" + marker])
                self.assertEqual(directives(socket, "StopWhenUnneeded"), ["yes"])
                self.assertEqual(directives(socket, "WantedBy"), [])
                self.assertEqual(directives(service, "Requires"), [socket])
                self.assertEqual(directives(service, "Sockets"), [socket])
                self.assertEqual(directives(service, "Restart"), ["no"])
                self.assertEqual(directives(service, "OnFailure"), [f"screening-alarm@{service}"])
                self.assertEqual(directives(service, "ExecStartPre"), [
                    f"+/usr/bin/mkdir -m 0700 {marker}",
                    f"+/usr/bin/sync -f {LOCKS}",
                    "/usr/local/libexec/verify-screening",
                ])

    def test_alarm(self):
        alarm = "screening-alarm@.service"
        self.assertIn("%i.socket", directives(alarm, "Conflicts"))
        self.assertIn("%i.socket", directives(alarm, "After"))
        self.assertEqual(directives(alarm, "ExecStart")[:2], [
            f"/usr/bin/mkdir -p -m 0700 {LOCKS}/%i",
            f"/usr/bin/sync -f {LOCKS}",
        ])

    def test_stop_hook(self):
        for name in ("screening", "screening-web", "screening-hint"):
            hook, = directives(name + ".service", "ExecStopPost")
            command, option, script = shlex.split(hook)
            self.assertEqual((command, option), ("+:/bin/sh", "-c"))
            # Redirect the marker to a disposable tree and stub Linux sync -f.
            with tempfile.TemporaryDirectory() as tmp:
                marker = Path(tmp) / name
                script = script.replace(LOCKS, shlex.quote(tmp))
                script = script.replace("/usr/bin/sync", "true").replace("/usr/bin/rmdir", "rmdir")
                for result, code, status, locked in [
                    ("success", "exited", "0", False),
                    ("success", "killed", "TERM", True),
                    ("exit-code", "exited", "1", True),
                    ("signal", "killed", "KILL", True),
                    ("timeout", "exited", "0", True),
                    ("resources", "", "", True),
                ]:
                    with self.subTest(name=name, result=result, code=code, status=status):
                        marker.mkdir(exist_ok=True)
                        env = dict(os.environ, SERVICE_RESULT=result, EXIT_CODE=code, EXIT_STATUS=status)
                        subprocess.run(["/bin/sh", "-c", script], env=env, check=True)
                        self.assertEqual(marker.exists(), locked)


if __name__ == "__main__":
    unittest.main()
