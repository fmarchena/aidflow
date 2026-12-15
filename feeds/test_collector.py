"""Offline tests with synthetic source payloads. Run from feeds with python -B -m unittest."""
import io
import json
import os
import sys
import unittest
from contextlib import redirect_stderr, redirect_stdout
from datetime import datetime, timezone
from email.utils import formatdate
from pathlib import Path
from unittest.mock import MagicMock, patch
from urllib.error import HTTPError

import collector as c

CATALOG = Path(__file__).resolve().parents[1] / "api/src/places.json"
PLACES = {int(k): p for k, p in json.loads(CATALOG.read_text()).items()}
NOW = int(datetime(2026, 7, 1, 2, 15, tzinfo=timezone.utc).timestamp())


class CollectorTests(unittest.TestCase):
    def setUp(self):
        env = patch.dict(os.environ, {}, clear=True)
        env.start()
        self.addCleanup(env.stop)
        blocked = patch.object(c.client, "open", side_effect=AssertionError("network in offline test"))
        blocked.start()
        self.addCleanup(blocked.stop)

    def test_schedule_all_places_and_quotas(self):
        windows = [c.schedule(PLACES, NOW + 600*i) for i in range(12)]
        self.assertEqual(len(PLACES), 623)
        self.assertEqual(set().union(*windows), set(PLACES))
        self.assertTrue(all(set(c.PANAMA) <= set(w) and len(w) <= 58 for w in windows))
        self.assertEqual(sum(map(len, windows)), 617 + 6*12)
        self.assertLess((sum(map(len, windows))*12 + len(PLACES))*31, 300000)
        for place in PLACES.values():
            self.assertIsNotNone(c.event("FL", "FL1", NOW, place["lat"], place["lon"],
                                         None, None, "", "", NOW), place["name"])

    def test_prime_once(self):
        with patch.object(c.time, "sleep") as sleep:
            work = list(c.prime(PLACES))
        sleep.assert_called_once_with(65)
        self.assertEqual(len(work), 12)
        self.assertTrue(all(src == "open_meteo" and len(ids) <= 55 for src, ids in work))
        self.assertCountEqual([i for _, ids in work for i in ids], list(PLACES))

    def test_weather_grid_order_missing_values_and_location_id_zero(self):
        ids = list(c.PANAMA)[:3]
        items = [{"latitude": PLACES[i]["lat"], "longitude": PLACES[i]["lon"],
                  "location_id": n, "current": {"time": NOW, "interval": 900,
                  "temperature_2m": 24.7+n, "precipitation": 0.2, "wind_speed_10m": 7.2,
                  "wind_gusts_10m": 10.2, "weather_code": 61}} for n, i in enumerate(ids)]
        items[0].pop("location_id")
        items[2]["current"]["wind_speed_10m"] = None
        with patch.object(c, "fetch", return_value=c.encode(items[::-1])):
            rows = c.weather(PLACES, NOW, ids)
        self.assertEqual({x["place"]: x["temp"] for x in rows}, {ids[1]: 25.7, ids[0]: 24.7})
        self.assertEqual(rows[0]["mm"], 0.2)
        items[0]["latitude"] = -80
        with patch.object(c, "fetch", return_value=c.encode(items)), self.assertRaises(ValueError):
            c.weather(PLACES, NOW, ids)
        with patch.object(c, "fetch", return_value=c.encode(items[:1])), self.assertRaises(ValueError):
            c.weather(PLACES, NOW, ids)

    def test_gdacs_current_regional_uses_origin_time_and_clean_url(self):
        stamp = lambda timestamp: formatdate(timestamp, usegmt=True)
        item = f"""<item><title>Event UTC, extra</title><link>http://invalid.example</link>
              <d:eventtype>EQ</d:eventtype><d:eventid>42</d:eventid><d:alertlevel>Orange</d:alertlevel>
              <d:iscurrent>true</d:iscurrent><g:point>18.22 -66.59</g:point>
              <d:fromdate>{stamp(NOW-1200)}</d:fromdate><pubDate>{stamp(NOW)}</pubDate>
              <d:severity value="5.2" unit="M" /></item>"""
        items = (item + item + item.replace("42<", "43<").replace("true", "false")
                 + item.replace("42<", "44<").replace("18.22", "73.2"))
        rss = (f'<rss xmlns:d="urn:gdacs" xmlns:g="urn:georss"><channel><title>GDACS</title>'
               f'<pubDate>{stamp(NOW)}</pubDate>{items}</channel></rss>')
        with patch.object(c, "fetch", return_value=rss.encode()):
            rows = c.gdacs(PLACES, NOW)
        self.assertEqual(len(rows), 1)
        r = rows[0]
        self.assertEqual((r["id"], r["at"], r["mag"], r["level"]), ("EQ42", NOW-1200, 5.2, 2))
        self.assertTrue(r["url"].startswith("https://www.gdacs.org/"))
        with patch.object(c, "fetch", return_value=rss.encode()), self.assertRaises(ValueError):
            c.gdacs(PLACES, NOW + 1900)

    def test_xml_rejects_doctype_and_other_feed(self):
        for data in [b'<!DOCTYPE rss [<!ENTITY a "test">]><rss>&a;</rss>', b'<html/>']:
            with self.assertRaises(ValueError):
                c.xml(data, "rss")

    def test_usgs_region_lat_lon_age_and_deleted(self):
        quake = {"id": "us1234", "properties": {"type": "earthquake", "time": (NOW-60)*1000,
                 "title": "Report", "mag": 5.2, "alert": None},
                 "geometry": {"coordinates": [-52.3, 4.9, 10]}}
        rows = [quake, {**quake, "properties": {**quake["properties"], "status": "deleted"}},
                {**quake, "properties": {**quake["properties"], "time": (NOW-86500)*1000}},
                {**quake, "geometry": {"coordinates": [-81, 32, 10]}}]
        feed = {"type": "FeatureCollection", "metadata": {"generated": NOW*1000}, "features": rows}
        with patch.object(c, "fetch", return_value=c.encode(feed)):
            result = c.usgs(PLACES, NOW)
        self.assertEqual(len(result), 1)
        self.assertEqual((result[0]["lat"], result[0]["lon"], result[0]["level"]), (4.9, -52.3, 0))

    def test_emsc_public_id_precision_and_known_earthquakes_only(self):
        item = {"id":"internal_id", "geometry":{"coordinates":[-62,14,-29]},
                "properties":{"time":"2026-07-01T02:14:52.123Z", "source_id":"123",
                              "mag":4.7,"flynn_region":"CARIBBEAN","evtype":"ke"}}
        items = [item, {**item, "properties": {**item["properties"], "source_id":"222","evtype":"kx"}}]
        with patch.object(c, "fetch", return_value=c.encode({"type":"FeatureCollection","features":items})) as get:
            rows = c.emsc(PLACES, NOW)
        self.assertEqual(get.call_args.args[1]["minmag"],4.5)
        self.assertEqual(len(rows), 1)
        r = rows[0]
        self.assertEqual((r["at"],r["level"],r["mag"],r["id"]), (NOW-8,0,4.7,"123"))
        self.assertTrue(r["url"].endswith("?id=123"))

    def test_geofon_text_utc_latlon_and_atomic_failure(self):
        header = "#EventID|Time|Latitude|Longitude|Magnitude|EventLocationName|EventType\n"
        item = "gfz123|2026-07-01T02:14:56.8|4.85|-54.1|5.12|Test|earthquake\n"
        body = header+item+item.replace("gfz123","gfz456").replace("earthquake","quarry blast")
        with patch.object(c, "fetch", return_value=body.encode()):
            rows = c.geofon(PLACES, NOW)
        self.assertEqual(len(rows), 1)
        r = rows[0]
        self.assertEqual((r["at"],r["lat"],r["lon"],r["mag"]), (NOW-4,4.85,-54.1,5.12))
        self.assertTrue(r["url"].endswith("?id=gfz123"))
        with patch.object(c, "fetch", return_value=b"<html>maintenance"), self.assertRaises(ValueError):
            c.geofon(PLACES, NOW)

    def test_fdsn_no_content_does_not_create_fake_event(self):
        with patch.object(c, "fetch", return_value=b""):
            self.assertEqual(c.geofon(PLACES,NOW),[])
            self.assertEqual(c.emsc(PLACES,NOW),[])

    def test_border_wait_direction_timezone_and_freshness(self):
        port = """<port><port_number>250401</port_number><border>Mexican Border</border>
            <port_status>Open</port_status><date>06/30/2026</date>
            <port_name>San Ysidro</port_name><passenger_vehicle_lanes><standard_lanes>
            <operational_status>delay</operational_status><update_time>At 7:00 pm PDT</update_time>
            <delay_minutes>60</delay_minutes></standard_lanes></passenger_vehicle_lanes></port>"""
        body = ("<border_wait_time>" + port + port.replace("7:00", "5:00")
                + port.replace("Mexican", "Canadian") + port.replace("Open", "Closed")
                + port.replace("PDT", "???") + "</border_wait_time>")
        with patch.object(c, "fetch", return_value=body.encode()):
            rows = c.cbp(PLACES, NOW)
        self.assertEqual(rows, [{"id": "250401", "place": 1159150751, "title": "San Ysidro",
                                 "at": NOW - 900, "delay": 60}])

    def test_traffic_local_selection(self):
        ids = [next(i for i, p in PLACES.items() if p["country"] == cc)
               for cc in ("PAN", "CRI", "MEX", "COL")]
        data = {"flowSegmentData": {"currentSpeed": 24, "freeFlowSpeed": 50,
                                    "roadClosure": False, "confidence": .9}}
        with patch.dict(os.environ, TOMTOM_API_KEY="fixture",
                        AIDFLOW_TRAFFIC_PLACES=",".join(map(str, ids))), \
                patch.object(c, "fetch", return_value=c.encode(data)) as get:
            self.assertEqual([r["place"] for r in c.tomtom(PLACES, NOW)], ids)
            for invalid in ("1", "https://example.org", ",".join(map(str, c.PANAMA))):
                os.environ["AIDFLOW_TRAFFIC_PLACES"] = invalid
                with self.assertRaises(ValueError):
                    c.tomtom(PLACES, NOW)
            self.assertEqual(get.call_count, 4)

    def test_traffic_opt_in_and_rate_budget(self):
        self.assertIsNone(c.tomtom(PLACES, NOW))
        data = {"flowSegmentData": {"currentSpeed": 15, "freeFlowSpeed": 55, "roadClosure": False,
                                    "confidence": 0.64, "coordinates": {"coordinate": []}}}
        with patch.dict(os.environ, TOMTOM_API_KEY="fixture"), patch.object(c, "fetch", return_value=c.encode(data)) as get:
            windows = [c.tomtom(PLACES, NOW + 600 * n) for n in range(4)]
        self.assertEqual(get.call_count, 14)
        self.assertLess(get.call_count * 36 * 31, 20000)
        markets = [{PLACES[r["place"]]["country"] for r in w} for w in windows]
        self.assertEqual(markets[:2], markets[2:])
        self.assertFalse(markets[0] & markets[1])
        self.assertEqual(markets[0] | markets[1], {"MEX", "COL", "ARG", "BRA", "PER", "CHL", "URY"})
        self.assertLessEqual(max(map(len, windows)), 4)
        self.assertNotIn("coordinates", windows[0][0])

    def test_batch_limits_in_bytes_and_empty_source(self):
        rows = [{"id": i, "title": "🌎" * 100} for i in range(170)]
        packets = list(c.batches("gdacs", NOW, rows))
        self.assertTrue(all(len(p) <= 29000 and len(json.loads(p)["rows"]) <= 75 for p in packets))
        self.assertEqual(rows, [r for p in packets for r in json.loads(p)["rows"]])
        self.assertEqual(len(list(c.batches("cbp", NOW, []))), 1)
        with self.assertRaises(ValueError):
            list(c.batches("gdacs", NOW, [{"title": "x"*30000}]))

    def test_mixed_results_do_not_disclose_secret_or_abort_neighbors(self):
        blocked = HTTPError("https://invalid.example/?key=fake-secret", 403, "fake-secret", None, None)
        stdout, stderr = io.StringIO(), io.StringIO()
        with patch.dict(c.SOURCES, {"usgs": MagicMock(side_effect=blocked),
                                    "gdacs": MagicMock(return_value=[])}, clear=False), \
                patch.object(sys, "argv", ["collector", "--dry-run", "--source", "usgs",
                                           "--source", "gdacs", "--source", "tomtom"]), \
                redirect_stdout(stdout), redirect_stderr(stderr):
            self.assertEqual(c.main(), 0)
        self.assertNotIn("fake-secret", stdout.getvalue()+stderr.getvalue())
        self.assertEqual([json.loads(line)["status"] for line in stdout.getvalue().splitlines()],
                         ["error", "ok", "unconfigured"])

    def test_authorization_sent_only_to_import(self):
        dest = "http://api/api/aidflow/signals/import"
        with patch.object(c.client, "open") as transport:
            transport.return_value.__enter__.return_value.status = 200
            c.send(dest, "fixture", b"{}")
        req = transport.call_args.args[0]
        self.assertEqual(req.get_method(), "POST")
        self.assertEqual(req.get_header("Authorization"), "Bearer fixture")
        self.assertIsNone(c.NoRedirect().redirect_request(req, None, 302, "", {}, "https://invalid.example"))
        with patch.dict(os.environ, AIDFLOW_IMPORT_URL="http://invalid.example/api/aidflow/signals/import",
                        AIDFLOW_COLLECTOR_TOKEN="fixture"), patch.object(sys, "argv", ["collector"]), \
                redirect_stderr(io.StringIO()), self.assertRaises(SystemExit):
            c.main()


if __name__ == "__main__":
    unittest.main()
