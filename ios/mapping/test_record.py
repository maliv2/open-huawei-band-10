from contextlib import redirect_stdout
from io import StringIO
import unittest
import record


class Metadata(unittest.TestCase):
    def test_steps(self):
        rows = record.plan()
        self.assertEqual(set(code[0] for code in rows), set("BWMNFADHSGLR"))
        self.assertEqual(len(rows["M02"]), 7)
        self.assertTrue(all(a.strip() for row in rows.values() for a in row))

    def test_whitelist(self):
        self.assertEqual(record.event(["TX", 15, 1, 244]), "TX 0F/01 244")
        for data in (["TX", 1, 1, 8, "raw"], ["RX", True, 1, 8], ["TX", 1, -1, 8],
                     ["other", 1, 1, 9], ["RX", 1, 1, 65535], None):
            self.assertIsNone(record.event(data))

    def test_weather_status(self):
        self.assertEqual(record.weather_status(["status", 8, 100000]), "0F/08 0x000186A0")
        for data in (["status", 2, 100000], ["status", 1, -1], ["status", 8, "raw"],
                     ["status", 8, 0, "extra"], ["status", True, 10]):
            self.assertIsNone(record.weather_status(data))

    def test_report(self):
        out = StringIO()
        with redirect_stdout(out):
            record.report(["1\tIDLE\tBLE\tTX 01/08 12", "2\tM02.1\tBLE\tTX 01/08 12",
                           "3\tM02.1\tRESULT\tok", "4\tM02.1\tBLE\tRX raw",
                           "5\tM02.2\tRESULT\tskip"])
        self.assertEqual(out.getvalue(), "IDLE ? TX 01/08 ×1\nM02.1 ok TX 01/08 ×1*\nM02.2 skip —\n")

    def test_weather_ack_is_not_a_display_confirmation(self):
        out = StringIO()
        with redirect_stdout(out):
            record.report(["10\tW03.0\tSTATUS\t0F/08 0x000186A0",
                           "11\tW03.0\tSTATUS\t18/03 0x000186A0",
                           "12\tW03.0\tRESULT\tno"])
        self.assertEqual(out.getvalue(), "W03.0 no 0F/08 0x000186A0 ×1\n")

    def test_legacy(self):
        out = StringIO()
        with redirect_stdout(out):
            record.legacy(["[00:01] CB.TX char=FE01 hex=5a00050001080100abcd",
                           "[00:02] CB.RX handle=nil hex=5a00ef01000f0401ffff",
                           "[00:03] CB.RX handle=nil hex=5a00ef0201010203ffff",
                           "[00:04] AES.DEC ignored"])
        self.assertEqual(out.getvalue(), "01/08 TX 1 RX 0\n0F/04 TX 0 RX 1\n")


if __name__ == "__main__":
    unittest.main()
