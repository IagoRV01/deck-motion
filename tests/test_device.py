import struct
import unittest

from deckmotion.device import parse_report


class ReportTest(unittest.TestCase):
    def test_parse(self):
        data = bytearray(64)
        data[2] = 9
        data[9] = 0x80   # L5
        data[13] = 0x04  # R4
        struct.pack_into("<I", data, 4, 1234)
        struct.pack_into("<6h", data, 24, 0, 16384, -8192, 160, 0, -16)
        struct.pack_into("<2H", data, 44, 0, 32767)
        s = parse_report(bytes(data))
        self.assertEqual(s, (1234, (0, 1, -0.5), (10, 0, -1), 0, 1, {"L5", "R4"}))
        data[2] = 4
        self.assertIsNone(parse_report(bytes(data)))


if __name__ == "__main__":
    unittest.main()
