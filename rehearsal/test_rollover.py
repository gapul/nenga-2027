import datetime
import unittest

from rollover import stamp


class RolloverTest(unittest.TestCase):
    def test_new_year(self):
        self.assertEqual(stamp(datetime.date(2027, 1, 1)), "2027-01-01")


def check(year):
    day = datetime.date(year, 12, 28)
    return lambda self: self.assertEqual(stamp(day), day.isoformat())


for year in range(2001, 2027):
    setattr(RolloverTest, f"test_december_{year}", check(year))
