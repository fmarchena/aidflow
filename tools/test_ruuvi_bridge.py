"""Published Ruuvi RAWv2 example and boundary behavior. No Bluetooth required."""
import unittest
from ruuvi_bridge import decode, destination


class BridgeTest(unittest.TestCase):
    raw = bytes.fromhex("0512FC5394C37C0004FFFC040CAC364200CDCBB8334C884F")
    tag = "cbb8334c884f"

    def test_raw_v2(self):
        result = decode(self.raw, self.tag, "QA-01", 1234)
        self.assertEqual(result, {"at": 1234, "celsius": 24.3, "humidity": 53.49,
                                  "mv": 2977, "serial": "QA-01"})

    def test_negative_temperature(self):
        data = bytearray(self.raw)
        data[1:3] = (-850).to_bytes(2, "big", signed=True)
        data[13:15] = b"\xff\xff"
        result = decode(data, self.tag, "test", 1)
        self.assertEqual(result["celsius"], -4.25)
        self.assertNotIn("mv", result)

    def test_other_device_or_invalid_sample(self):
        self.assertIsNone(decode(self.raw, "000000000000", "T", 1))
        self.assertIsNone(decode(self.raw[:-1], self.tag, "T", 1))
        for offset, invalid in [(0, b"\x03"), (1, b"\x80\x00"), (3, b"\xff\xff")]:
            raw = bytearray(self.raw)
            raw[offset:offset + len(invalid)] = invalid
            self.assertIsNone(decode(raw, self.tag, "T", 1))

    def test_tls(self):
        for base in ["http://example.org", "https://user@example.org", "https://x.invalid/?key=1"]:
            with self.assertRaises(ValueError):
                destination(base)
        self.assertEqual(destination("https://example.org/api/aidflow/"),
                         "https://example.org/api/aidflow/sensors/reading")


if __name__ == "__main__":
    unittest.main()
