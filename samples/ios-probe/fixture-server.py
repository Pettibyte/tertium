#!/usr/bin/env python3
"""Serve the weather sample's NWS fixtures for Simulator tests, offline.

The harness runs this before `xcodebuild test`, and the app reaches it
through the `TERTIUM_NWS_BASE` simulator seam. Two rewrites keep the run
offline and current: icon URLs point back at this server, and forecast
timestamps are re-anchored to the location's civil date right now, so a
"Tonight" heading stays correct whenever the suite runs.
"""

import argparse
import datetime as dt
import http.server
import json
import re
import urllib.parse
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
FIXTURES = ROOT / "weather" / "fixtures" / "nws"
ICONS = ROOT / "weather" / "fixtures" / "icons"
NATIVE_USER_AGENT = "Tertium github.com/Pettibyte/tertium-ui/"

# The same coordinate and station keys the Web journey intercepts.
POINTS = {
    "47.6062,-122.3321": "seattle",
    "25.7617,-80.1918": "miami",
    "34.0522,-118.2437": "night",
    "41.8781,-87.6298": "broken",
    "36.1699,-115.1398": "unsaved",
    "39.7392,-104.9903": "denver",
    "33.4484,-112.074": "phoenix",
    "32.2226,-110.9747": "nulls",
}
STATIONS = {
    "KSEA": "seattle", "KMIA": "miami", "KKLX": "night", "KORD": "broken",
    "KLAS": "unsaved", "KDEN": "denver", "KPHX": "phoenix", "KTUS": "nulls",
}

ISO = re.compile(
    r"^(\d{4})-(\d{2})-(\d{2})T(\d{2}):(\d{2}):(\d{2})(Z|[+-]\d{2}:\d{2})$"
)


def offset_seconds(text):
    """The numeric offset of an ISO timestamp, in seconds."""
    match = ISO.match(text)
    if not match:
        return 0
    offset = match.group(7)
    if offset == "Z":
        return 0
    sign = -1 if offset[0] == "-" else 1
    return sign * (int(offset[1:3]) * 3600 + int(offset[4:6]) * 60)


def iso_instant(text):
    """The UTC instant a fixture timestamp names, in seconds."""
    match = ISO.match(text)
    if not match:
        return None
    year, month, day, hour, minute, second = (int(match.group(i)) for i in range(1, 7))
    naive = dt.datetime(year, month, day, hour, minute, second, tzinfo=dt.timezone.utc)
    return int(naive.timestamp()) - offset_seconds(text)


def anchor_shift(first_start):
    """Seconds to shift a fixture so its first period is the location's today.

    The fixture's first period names a local hour in the location's zone.
    Re-anchoring it to the same local hour on the current civil date keeps
    day and night periods aligned with the real today, without a time-zone
    database.
    """
    instant = iso_instant(first_start)
    match = ISO.match(first_start)
    if instant is None or match is None:
        return 0
    zone = dt.timezone(dt.timedelta(seconds=offset_seconds(first_start)))
    local_now = dt.datetime.now(dt.timezone.utc).astimezone(zone)
    anchor = dt.datetime(
        local_now.year, local_now.month, local_now.day,
        int(match.group(4)), int(match.group(5)), int(match.group(6)),
        tzinfo=zone,
    )
    return int(anchor.timestamp()) - instant


def shift_iso(text, shift):
    """Add `shift` seconds to an ISO timestamp, keeping its offset spelling."""
    match = ISO.match(text)
    if not match:
        return text
    instant = iso_instant(text)
    if instant is None:
        return text
    shifted = dt.datetime.fromtimestamp(instant + shift, dt.timezone.utc)
    offset = match.group(7)
    if offset == "Z":
        return shifted.isoformat().replace("+00:00", "Z")
    local = dt.datetime.fromtimestamp(
        instant + shift + offset_seconds(text), dt.timezone.utc
    )
    return (
        f"{local.year:04d}-{local.month:02d}-{local.day:02d}"
        f"T{local.hour:02d}:{local.minute:02d}:{local.second:02d}{offset}"
    )


def shift_timestamps(node, shift):
    """Recursively shift startTime, endTime, and timestamp fields."""
    if isinstance(node, list):
        return [shift_timestamps(item, shift) for item in node]
    if isinstance(node, dict):
        shifted = {}
        for key, value in node.items():
            if isinstance(value, str) and key in ("startTime", "endTime", "timestamp"):
                shifted[key] = shift_iso(value, shift)
            else:
                shifted[key] = shift_timestamps(value, shift)
        return shifted
    return node


def fixture_file(path):
    """Map one NWS request path onto its fixture file, or None."""
    if path.startswith("/points/"):
        key = POINTS.get(path[len("/points/"):])
        return FIXTURES / key / "points.json" if key else None
    forecast = re.match(r"^/fixture/(\w+)/forecast$", path)
    if forecast:
        return FIXTURES / forecast.group(1) / "forecast.json"
    stations = re.match(r"^/fixture/(\w+)/stations$", path)
    if stations:
        return FIXTURES / stations.group(1) / "stations.json"
    observation = re.match(r"^/stations/(\w+)/observations/latest$", path)
    if observation:
        key = STATIONS.get(observation.group(1))
        return FIXTURES / key / "observation.json" if key else None
    return None


class Handler(http.server.BaseHTTPRequestHandler):
    """Serve fixtures, icons, and the two offline rewrites."""

    port = 0

    def do_HEAD(self):
        # Some clients probe with HEAD; answer headers only.
        self.do_GET(head_only=True)

    def do_GET(self, head_only=False):
        path = urllib.parse.urlparse(self.path).path
        body = None
        content_type = "application/json"
        if path.startswith("/icons/fixture/"):
            file = ICONS / path[len("/icons/fixture/"):]
            if file.is_file():
                body = file.read_bytes()
                content_type = "image/png"
        else:
            # Verify the native client on the wire, not the renderer's image requests.
            agents = self.headers.get_all("User-Agent", [])
            print(f"{path} User-Agent: {agents!r}", flush=True)
            if agents != [NATIVE_USER_AGENT]:
                self.send_error(400, "Unexpected native User-Agent")
                return
            file = fixture_file(path)
            if file is not None and file.is_file():
                data = json.loads(file.read_text())
                properties = data.get("properties", {})
                periods = properties.get("periods")
                if isinstance(periods, list) and periods:
                    data = shift_timestamps(data, anchor_shift(periods[0]["startTime"]))
                elif isinstance(properties.get("timestamp"), str):
                    data = shift_timestamps(data, anchor_shift(properties["timestamp"]))
                # Icons load from this server, never from the live NWS.
                text = json.dumps(data).replace(
                    "https://api.weather.gov/icons/",
                    f"http://127.0.0.1:{self.port}/icons/",
                )
                body = text.encode()
        if body is None:
            self.send_response(404)
            self.send_header("Content-Length", "0")
            self.end_headers()
            return
        self.send_response(200)
        self.send_header("Content-Type", content_type)
        self.send_header("Cache-Control", "public, max-age=3600")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        if not head_only:
            self.wfile.write(body)

    def log_message(self, format, *args):
        # Keep the harness output quiet; the test bundle is the record.
        pass


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--port", type=int, default=4398)
    port = parser.parse_args().port
    Handler.port = port
    server = http.server.ThreadingHTTPServer(("127.0.0.1", port), Handler)
    print(f"weather fixture server: http://127.0.0.1:{port}", flush=True)
    server.serve_forever()


if __name__ == "__main__":
    main()