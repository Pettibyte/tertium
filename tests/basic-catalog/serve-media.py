#!/usr/bin/env python3
"""Serve only the three synthetic catalog assets to the local iOS simulator."""
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import re

MEDIA = Path(__file__).with_name('media')
TYPES = {'/pattern.png': 'image/png', '/pattern.mp4': 'video/mp4', '/tone.m4a': 'audio/mp4'}


class Media(BaseHTTPRequestHandler):
    def do_HEAD(self):
        """Expose the asset size without sending its bytes."""
        self.serve(False)

    def do_GET(self):
        """AVPlayer probes small byte ranges before it starts playback."""
        self.serve(True)

    def serve(self, body):
        """Handle whole assets and single byte ranges, never arbitrary local files."""
        if self.path not in TYPES:
            return self.send_error(404)
        data = (MEDIA / self.path[1:]).read_bytes()
        part = re.fullmatch(r'bytes=(\d+)-(\d*)', self.headers.get('Range', ''))
        if part:
            start = int(part[1])
            end = min(len(data) - 1, int(part[2] or len(data)))
            if start > end:
                return self.send_error(416)
            self.send_response(206)
            self.send_header('Content-Range', f'bytes {start}-{end}/{len(data)}')
            data = data[start:end + 1]
        else:
            self.send_response(200)
        self.send_header('Accept-Ranges', 'bytes')
        self.send_header('Content-Type', TYPES[self.path])
        self.send_header('Content-Length', str(len(data)))
        self.end_headers()
        if body:
            self.wfile.write(data)


if __name__ == '__main__':
    ThreadingHTTPServer(('127.0.0.1', 4399), Media).serve_forever()
