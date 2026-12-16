"""W3C client for the packaged Tauri/WebKitGTK window under X11."""

import json
import os
import signal
import socket
import subprocess
import time
import urllib.error
import urllib.request
from contextlib import closing
from pathlib import Path


def until(probe, seconds=100):
    end = time.monotonic() + seconds
    last = None
    while time.monotonic() < end:
        try:
            last = probe()
            if last:
                return last
        except (RuntimeError, OSError) as error:
            last = str(error)
        time.sleep(0.12)
    raise AssertionError(f"timed out waiting for {probe}: {last!r}")


def port():
    with closing(socket.socket()) as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


def xdo(*args):
    return subprocess.check_output(
        ["xdotool", *map(str, args)], text=True, stderr=subprocess.DEVNULL
    ).strip()


class Desktop:
    def __init__(self, executable, session_dir, evidence, extra_env=None):
        self.exe = Path(executable).resolve(strict=True)
        self.profile = Path(session_dir)
        self.evidence = Path(evidence)
        self.evidence.mkdir(parents=True, exist_ok=True)
        self.folder = self.profile / "Documents/JKオフィス"
        self.env = dict(
            os.environ,
            TAURI_WEBVIEW_AUTOMATION="true",
            GDK_BACKEND="x11",
            GTK_USE_PORTAL="0",
            GSETTINGS_BACKEND="memory",
            LIBGL_ALWAYS_SOFTWARE="1",
            XDG_CONFIG_HOME=str(self.profile / "config"),
            XDG_DATA_HOME=str(self.profile / "data"),
            XDG_CACHE_HOME=str(self.profile / "cache"),
        )
        runtime = self.profile / "runtime"
        runtime.mkdir(mode=0o700, exist_ok=True)
        self.env["XDG_RUNTIME_DIR"] = str(runtime)
        if extra_env:
            self.env.update(extra_env)
        config = Path(self.env["XDG_CONFIG_HOME"])
        config.mkdir(parents=True, exist_ok=True)
        (self.profile / "Documents").mkdir(parents=True, exist_ok=True)
        (config / "user-dirs.dirs").write_text(
            f'XDG_DOCUMENTS_DIR="{self.profile}/Documents"\n'
        )
        self.http = urllib.request.build_opener(urllib.request.ProxyHandler({}))
        self.proc = self.session = None

    def call(self, method, path, data=None):
        req = urllib.request.Request(
            self.base + path,
            method=method,
            headers={"Content-Type": "application/json"},
            data=None if data is None else json.dumps(data).encode(),
        )
        try:
            with self.http.open(req, timeout=120) as response:
                return json.load(response)["value"]
        except urllib.error.HTTPError as error:
            raise RuntimeError(error.read().decode()) from error

    def start(self, *args):
        outer, inner = port(), port()
        cmd = [
            os.environ.get("TAURI_DRIVER", "tauri-driver"),
            "--port",
            str(outer),
            "--native-port",
            str(inner),
        ]
        if os.environ.get("WEBKIT_DRIVER"):
            cmd += ["--native-driver", os.environ["WEBKIT_DRIVER"]]
        self.base = f"http://127.0.0.1:{outer}"
        with (self.evidence / "webdriver.log").open("a") as log:
            self.proc = subprocess.Popen(
                cmd,
                env=self.env,
                stdout=log,
                stderr=subprocess.STDOUT,
                start_new_session=True,
            )
        until(lambda: self.call("GET", "/status")["ready"])
        caps = {"tauri:options": {"application": str(self.exe), "args": list(args)}}
        self.session = (
            "/session/"
            + self.call("POST", "/session", {"capabilities": {"alwaysMatch": caps}})[
                "sessionId"
            ]
        )
        return self

    def stop(self):
        if self.proc:
            try:
                os.killpg(self.proc.pid, signal.SIGTERM)
            except ProcessLookupError:
                pass
            try:
                self.proc.wait(timeout=8)
            except subprocess.TimeoutExpired:
                os.killpg(self.proc.pid, signal.SIGKILL)
                self.proc.wait()
        self.proc = self.session = None

    def js(self, code, *args, asynchronous=False):
        return self.call(
            "POST",
            self.session + ("/execute/async" if asynchronous else "/execute/sync"),
            {"script": code, "args": args},
        )

    def wait(self, expression, *args):
        try:
            return until(lambda: self.js("return " + expression, *args))
        except AssertionError as error:
            snapshot = self.js(
                "return [location.href,document.title,document.body?.dataset.tool,document.documentElement.dataset.bodyFonts,document.querySelector('#document')?.getAttribute('aria-busy'),document.querySelector('#status')?.innerText,document.querySelector('#error')?.innerText]"
            )
            raise AssertionError((expression, args, snapshot)) from error

    def ready(self, tool=None):
        if tool:
            self.wait(
                "document.body?.dataset.tool===arguments[0] && document.documentElement.dataset.bodyFonts==='ready' && document.querySelector('#document').getAttribute('aria-busy')==='false'",
                tool,
            )
        else:
            self.wait(
                "document.querySelector('#tools')?.getAttribute('aria-busy')==='false' && document.querySelectorAll('#tools .tool').length===4"
            )
        assert self.js("return document.querySelector('#error').hidden"), self.js(
            "return document.querySelector('#error').textContent"
        )
        assert self.js(
            "return typeof window.__TAURI__?.core?.invoke==='function' && Number(document.querySelector('meta[name=jk-workspace]').content)>0"
        )
        self.js(
            "const done=arguments[0];requestAnimationFrame(()=>requestAnimationFrame(()=>done(true)))",
            asynchronous=True,
        )

    def click(self, selector):
        self.wait(
            "!!document.querySelector(arguments[0]) && !document.querySelector(arguments[0]).disabled",
            selector,
        )
        self.js("document.querySelector(arguments[0]).click()", selector)

    def pointer(self, selector, button=1):
        window = self.window()
        x, y, viewport = self.js(
            """
          const e=document.querySelector(arguments[0]); e.scrollIntoView({block:'center'});
          const r=e.getBoundingClientRect(); return [r.left+Math.min(20,r.width/2),r.top+r.height/2,innerHeight]
        """,
            selector,
        )
        native_size = dict(
            line.split("=", 1)
            for line in xdo("getwindowgeometry", "--shell", window).splitlines()
        )
        xdo(
            "mousemove",
            "--window",
            window,
            int(x),
            int(native_size["HEIGHT"]) - viewport + int(y),
            "click",
            button,
        )

    def fill(self, selector, text):
        self.js(
            "const e=document.querySelector(arguments[0]);e.focus();e.value=arguments[1];e.dispatchEvent(new Event('input',{bubbles:true}));",
            selector,
            text,
        )

    def go(self, path):
        self.js("location.assign(arguments[0])", path)

    def window(self):
        name = self.js("return document.title")
        return until(
            lambda: next(
                (
                    w
                    for w in xdo(
                        "search", "--onlyvisible", "--name", "JKオフィス"
                    ).splitlines()
                    if xdo("getwindowname", w) == name
                ),
                None,
            )
        )

    def dimensions(self, width, height):
        w = self.window()
        xdo("windowmove", w, 0, 0)
        for _ in range(5):
            inner = self.js("return [innerWidth,innerHeight]")
            if inner == [width, height]:
                return
            size = dict(
                line.split("=", 1)
                for line in xdo("getwindowgeometry", "--shell", w).splitlines()
            )
            xdo(
                "windowsize",
                "--sync",
                w,
                int(size["WIDTH"]) + width - inner[0],
                int(size["HEIGHT"]) + height - inner[1],
            )
            time.sleep(0.25)
        assert self.js("return [innerWidth,innerHeight]") == [width, height]
