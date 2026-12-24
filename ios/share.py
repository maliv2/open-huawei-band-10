"""Serve the latest IPA and relay encrypted Open Band 10 frames on the home LAN."""
import ipaddress
import os
import re
import plistlib
import zipfile
import socket
import subprocess
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.parse import urlsplit

PORT = 53317
TARGET = Path(__file__).resolve().parents[1] / "target"


PRIVATE_NETS = (
    ipaddress.ip_network("10.0.0.0/8"),
    ipaddress.ip_network("172.16.0.0/12"),
    ipaddress.ip_network("192.168.0.0/16"),
)


def is_private_ipv4(text):
    try:
        addr = ipaddress.ip_address(text)
    except ValueError:
        return False
    return addr.version == 4 and any(addr in net for net in PRIVATE_NETS)


def local_address():
    device, home = (TARGET / "home-network").read_text().splitlines()
    profile = subprocess.run(
        ["/usr/bin/nmcli", "-g", "GENERAL.CON-UUID", "device", "show", device],
        capture_output=True, text=True, timeout=4,
    )
    if profile.returncode or profile.stdout.strip() != home:
        raise OSError("Outside home network")
    addrs = subprocess.run(
        ["/usr/bin/nmcli", "-g", "IP4.ADDRESS", "device", "show", device],
        capture_output=True, text=True, timeout=4,
    )
    if addrs.returncode:
        raise OSError("No IPv4 address")
    for line in addrs.stdout.splitlines():
        ip = line.strip().split("/", 1)[0]
        if is_private_ipv4(ip):
            return ip
    raise OSError("Outside private LAN")


def latest_package():
    packages = []
    for path in TARGET.glob("*-unsigned.ipa"):
        if path.is_symlink() or not path.is_file():
            continue
        if match := re.fullmatch(r"(?:OpenBand10|BandRoute)-v([0-9]+[.][0-9]+[.][0-9]+)-unsigned[.]ipa", path.name):
            version = match[1]
            # Prefer the current filename if both names exist for the same release.
            order = (1, *map(int, version.split(".")), path.name.startswith("OpenBand10-"))
            packages.append((order, version, path))
        elif match := re.fullmatch(r"BandRoute-Beta([0-9]+)-unsigned[.]ipa", path.name):
            packages.append(((0, int(match[1])), None, path))
    order, version, path = max(packages)
    if version is None:
        return path, None, str(order[1])
    with zipfile.ZipFile(path) as ipa:
        entry = ipa.getinfo("Payload/OpenBand10.app/Info.plist")
        if entry.file_size > 1024 * 1024:
            raise ValueError("plist")
        info = plistlib.loads(ipa.read(entry))
        build = str(info["CFBundleVersion"])
        if info["CFBundleShortVersionString"] != version or not re.fullmatch("[0-9]+", build):
            raise ValueError("version")
        return path, version, build


class Share(BaseHTTPRequestHandler):
    timeout = 10

    def log_message(self, *args):
        pass

    def handle_one_request(self):
        # HTTP and the encrypted PC session share the existing LAN port.
        # No client-controlled network destination or filesystem path.
        try:
            if not is_private_ipv4(self.client_address[0]):
                return
            if self.rfile.peek(1)[:1] != b"B":
                return super().handle_one_request()
            header = self.rfile.readline(38)
            if header == b"BR2?\n":
                self.wfile.write(b"BR2!\n")
                return
            if not re.fullmatch(rb"BR2 [a-f0-9]{32}\n", header):
                return
            with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as app:
                app.settimeout(12)
                app.connect(b"\0band-route-v2-" + header[4:-1])
                app.sendall(header)
                with app.makefile("rb") as upstream:
                    nonce = upstream.read(16)
                    if len(nonce) != 16:
                        return
                    self.wfile.write(nonce)
                    self.forward_frame(self.rfile, app)
                    self.forward_frame(upstream, self.connection)
        except (OSError, ValueError):
            return

    @staticmethod
    def forward_frame(source, target):
        length = source.read(4)
        remaining = int.from_bytes(length, "big")
        if len(length) != 4 or not 28 <= remaining <= 16 * 1024 * 1024:
            raise ValueError("frame")
        target.sendall(length)
        while remaining:
            chunk = source.read(min(remaining, 65536))
            if not chunk:
                raise ValueError("short frame")
            target.sendall(chunk)
            remaining -= len(chunk)

    def do_HEAD(self):
        self.serve(False)

    def do_GET(self):
        self.serve(True)

    def serve(self, send_body):
        if not is_private_ipv4(self.client_address[0]):
            return self.send_error(403)
        if urlsplit(self.path).path not in ("/OpenBand10.ipa", "/BandRoute.ipa"):
            return self.send_error(404)
        try:
            path, version, build = latest_package()
            stream = path.open("rb")
        except (KeyError, ValueError, OSError, zipfile.BadZipFile, plistlib.InvalidFileException):
            return self.send_error(503)
        with stream:
            size = os.fstat(stream.fileno()).st_size
            first, last = 0, size - 1
            span = self.headers.get("Range")
            if span:
                match = re.fullmatch(r"bytes=(\d{0,16})-(\d{0,16})", span)
                if not match or not any(match.groups()):
                    return self.send_error(416)
                if match[1]:
                    first = int(match[1])
                    if match[2]:
                        last = min(last, int(match[2]))
                else:
                    first = max(0, size - int(match[2]))
                if first > last:
                    return self.send_error(416)
            self.send_response(206 if span else 200)
            if span:
                self.send_header("Content-Range", f"bytes {first}-{last}/{size}")
            self.send_header("Accept-Ranges", "bytes")
            self.send_header("Content-Type", "application/octet-stream")
            filename = path.name.replace("BandRoute-", "OpenBand10-")
            self.send_header("Content-Disposition", f'attachment; filename="{filename}"')
            self.send_header("Cache-Control", "no-store, max-age=0")
            self.send_header("X-BandRoute-Build", build)
            if version:
                self.send_header("X-BandRoute-Version", version)
            remaining = last - first + 1
            self.send_header("Content-Length", str(remaining))
            self.end_headers()
            if send_body:
                stream.seek(first)
                while remaining:
                    chunk = stream.read(min(65536, remaining))
                    if not chunk:
                        break
                    self.wfile.write(chunk)
                    remaining -= len(chunk)


if __name__ == "__main__":
    while True:
        try:
            address = local_address()
            with ThreadingHTTPServer((address, PORT), Share) as server:
                server.timeout = 5
                while address == local_address():
                    server.handle_request()
        except (OSError, ValueError, subprocess.TimeoutExpired):
            time.sleep(2)
