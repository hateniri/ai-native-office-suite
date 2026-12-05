"""Real sidecar subprocesses and loopback requests for restart tests."""

import json
import os
from pathlib import Path
import selectors
import subprocess
import sys
import urllib.request

from support import MCP, OWNER

# Allow for traced processes sharing a loaded host. Each wait is still bounded.
BARRIER_TIMEOUT = 180
HTTP_TIMEOUT = 120
PROCESS_EXIT_TIMEOUT = 60


def line_from(process):
    with selectors.DefaultSelector() as sel:
        sel.register(process.stdout, selectors.EVENT_READ)
        if not sel.select(timeout=BARRIER_TIMEOUT):
            raise TimeoutError("Child did not reach the test barrier")
    line = process.stdout.readline()
    if not line:
        raise RuntimeError(f"Child exited ({process.wait(timeout=PROCESS_EXIT_TIMEOUT)})")
    return line.strip()


class ProcessHarness:
    def process(self, args, env):
        package = str(Path(__file__).resolve().parents[1])
        process = subprocess.Popen(args, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                   env={**os.environ, "PYTHONPATH": package, **env}, text=True)
        self.addCleanup(self.stop, process)
        return process

    @staticmethod
    def stop(process):
        if process.poll() is None:
            process.kill()
        process.wait(timeout=PROCESS_EXIT_TIMEOUT)
        process.stdin.close()
        process.stdout.close()

    def http_server(self):
        p = self.process([sys.executable, "-m", "workflow_service", "--workspace", self.root,
                          "--state-dir", self.directory, "--office-mcp", MCP, "--port", "0"],
                         {"OFFICE_MCP_TOKEN": self.tokens[OWNER]})
        self.url = line_from(p)
        self.assertRegex(self.url, r"^http://127\.0\.0\.1:[0-9]+$")
        return p

    def http(self, user, path, data=None):
        request = urllib.request.Request(self.url + "/workflows" + path,
                                         data=None if data is None else json.dumps(data).encode(),
                                         headers={"Authorization": "Bearer " + self.tokens[user]})
        with urllib.request.build_opener(urllib.request.ProxyHandler({})).open(request, timeout=HTTP_TIMEOUT) as r:
            return json.load(r)
