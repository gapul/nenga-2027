import datetime as dt
import hashlib
from pathlib import Path
import tempfile
import unittest

from preflight import CLOSE, REQUIRED, edition, matches_record, settings_ok


class Preflight(unittest.TestCase):
    def test_expiry(self):
        before = CLOSE - dt.timedelta(seconds=1)
        data = 'END_AT=2027-01-08T00:00:00+09:00\nBUDGET=400000000\n'
        self.assertTrue(settings_ok(data, before, 400000000))
        self.assertFalse(settings_ok(data, CLOSE, 400000000))
        self.assertFalse(settings_ok(data, CLOSE + dt.timedelta(seconds=1), 400000000))
        self.assertFalse(settings_ok(data, before, 300000000))
        self.assertFalse(settings_ok(data + 'BUDGET=1\n', before, 400000000))

    def test_inputs(self):
        with tempfile.TemporaryDirectory() as tmp:
            project = Path(tmp)
            root = project / "screening"
            record = {}
            for name in (*REQUIRED, "src/ssh.rs", "screening/deploy/screening.service"):
                target = project / name
                target.parent.mkdir(parents=True, exist_ok=True)
                target.write_bytes(b"original")
                record[name] = hashlib.sha256(b"original").hexdigest()
            self.assertTrue(matches_record(root, record))
            for name in ("src/extra.rs", "build.rs", "screening/deploy/worker/public/private"):
                extra = project / name
                extra.write_bytes(b"new")
                self.assertFalse(matches_record(root, record))
                extra.unlink()
            for name in record:
                with self.subTest(name=name):
                    target = project / name
                    target.write_bytes(b"changed")
                    self.assertFalse(matches_record(root, record))
                    target.unlink()
                    self.assertFalse(matches_record(root, record))
                    target.symlink_to(project / ("Cargo.lock" if name == "Cargo.toml" else "Cargo.toml"))
                    self.assertFalse(matches_record(root, record))
                    target.unlink()
                    target.write_bytes(b"original")
            self.assertTrue(matches_record(root, record))

    def test_story(self):
        movie = [["  ❯ translate --count < flock | grep -Fx -f branch", "    2027  sheep", "  未"],
                 ["● Edited calendar.toml", "1  - year = 2026", "1  + year = 2027",
                  '- stem = "丙"', '+ stem = "丁"', '- branch = "午"', '+ branch = "未"']]
        self.assertTrue(all(edition(movie).values()))
        old = [["  $ bin/translate < word | tee branch", "  未"], movie[1]]
        self.assertFalse(edition(old)["translation"])
        for other in (movie[1:], movie[:1], [["$ git diff"]] + movie, [["uniq -c"]] + movie):
            self.assertFalse(all(edition(other).values()))


if __name__ == "__main__":
    unittest.main()
