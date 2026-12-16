"""Compare native output with the same revision's loopback Web library."""

from datetime import datetime, timedelta
import hashlib
import json
import os
import re
import shutil
import subprocess
import urllib.request
from pathlib import Path
from urllib.parse import quote


def digest(data):
    return hashlib.sha256(data).hexdigest()


def generated_fields(raw, extension):
    # Compare bytes directly. Replace only the three named values produced by
    # Library::create/write_new; indentation, line endings and every other ID remain.
    if extension == ".jmd":
        header = raw.split(b"---\n", 2)[1]
        rows = {
            key: re.search(rb"(?m)^" + key + rb": ([^\n]+)$", header)[1].strip(b"\"'")
            for key in (b"id", b"created_at", b"updated_at")
        }
        parts = [
            (
                key,
                value,
                rb"(?m)^(?P<head>"
                + key
                + rb": [\"']?)"
                + re.escape(value)
                + rb"(?=[\"']?$)",
            )
            for key, value in rows.items()
        ]
    else:
        doc = json.loads(raw)
        rows = {
            "id": doc["id"],
            "created_at": doc["meta"]["created_at"],
            "updated_at": doc["meta"]["updated_at"],
        }
        parts = [
            (
                key.encode(),
                value.encode(),
                rb'(?P<head>"'
                + key.encode()
                + rb'"\s*:\s*")'
                + re.escape(value.encode())
                + rb'(?=")',
            )
            for key, value in rows.items()
        ]
    normalized = raw
    values = {}
    for key, value, pattern in parts:
        if key == b"id":
            assert re.fullmatch(rb"[0-9A-HJKMNP-TV-Z]{26}", value), value
        else:
            timestamp = datetime.fromisoformat(value.decode().replace("Z", "+00:00"))
            assert timestamp.utcoffset() == timedelta(0), value
        normalized, count = re.subn(
            pattern, lambda m: m["head"] + b"<generated-" + key + b">", normalized
        )
        assert count == 1, (key, count)
        values[key.decode()] = value.decode()
    assert values["created_at"] == values["updated_at"]
    return normalized, values


class WebReference:
    def __init__(self, folder):
        self.folder = Path(folder)
        self.folder.mkdir(parents=True)
        program = os.environ.get("OFFICE_WEB_BIN") or shutil.which("office-web")
        if not program:
            raise RuntimeError("set OFFICE_WEB_BIN to the same revision's office-web")
        self.server = subprocess.Popen(
            [program, "--folder", self.folder, "0"],
            stdout=subprocess.PIPE,
            text=True,
            encoding="utf-8",
        )
        self.origin = self.server.stdout.readline().strip().rstrip("/")
        if not self.origin.startswith("http://127.0.0.1:"):
            raise RuntimeError(self.origin)
        self.http = urllib.request.build_opener(urllib.request.ProxyHandler({}))

    def close(self):
        self.server.terminate()
        self.server.wait(timeout=10)

    def call(self, path, body=None, method=None, media="application/json"):
        payload = (
            json.dumps(body).encode()
            if body is not None and not isinstance(body, bytes)
            else body
        )
        req = urllib.request.Request(
            self.origin + path,
            data=payload,
            method=method,
            headers={"Content-Type": media, "Origin": self.origin},
        )
        with self.http.open(req, timeout=30) as response:
            return json.load(response)

    def compare_created(self, tool, title, actual):
        name = self.call("/api/library", {"title": title, "tool": tool})["name"]
        assert actual.name == name
        native, web = actual.read_bytes(), (self.folder / name).read_bytes()
        normal_native, a = generated_fields(native, actual.suffix)
        normal_web, b = generated_fields(web, actual.suffix)
        assert normal_native == normal_web, (name, a, b)
        return dict(
            file=name,
            native_sha256=digest(native),
            web_sha256=digest(web),
            compared_sha256=digest(normal_native),
            generated_native=a,
            generated_web=b,
            excluded=[key for key in a if a[key] != b[key]],
        )

    def compare_pack(self, name, fixture, native):
        base = "/files/" + quote(name) + "/api/templates"
        self.call(
            base + "/packs/" + quote(fixture.name),
            fixture.read_bytes(),
            media="application/octet-stream",
        )
        web = self.call(base)
        assert web == native
        return web

    def remove_pack(self, name, pack_id):
        base = "/files/" + quote(name) + "/api/templates"
        self.call(base + "/packs/" + quote(pack_id), method="DELETE")
        return self.call(base)
