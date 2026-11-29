"""Run with python -m workflow_service from services/workflow-langgraph."""

import argparse
from http.server import BaseHTTPRequestHandler, HTTPServer
import json
import os
import time

from jsonschema import ValidationError

from .mcp import CoreError, Office
from .service import WorkflowService


class Handler(BaseHTTPRequestHandler):
    def reply(self, status, value):
        body = json.dumps(value, ensure_ascii=False).encode()
        self.send_response(status)
        self.send_header("Content-Type", "application/json; charset=utf-8")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def handle_workflow(self):
        auth = self.headers.get("Authorization", "").split()
        if len(auth) != 2 or auth[0] != "Bearer":
            return self.reply(401, {"error": "MCP bearer credential required"})
        service = self.server.service
        try:
            caller = Office(self.server.binary, self.server.workspace, auth[1])
        except (ConnectionError, BrokenPipeError):
            return self.reply(401, {"error": "MCP authentication failed"})
        try:
            with caller:
                parts = self.path.strip("/").split("/")
                if parts[0] != "workflows":
                    return self.reply(404, {"error": "Unknown endpoint"})
                if self.command == "POST":
                    length = int(self.headers.get("Content-Length", "0"))
                    if not 0 <= length <= 1024 * 1024:
                        return self.reply(413, {"error": "Request too large"})
                    args = json.loads(self.rfile.read(length) or b"{}")
                    if not isinstance(args, dict):
                        raise ValueError("Expected a JSON object")
                    if len(parts) == 1:
                        return self.reply(201, service.start(caller, **args))
                    actions = {"resume": service.respond, "cancel": service.cancel, "recover": service.recover}
                    if len(parts) == 3 and parts[2] in actions:
                        return self.reply(200, actions[parts[2]](caller, parts[1], **args))
                elif len(parts) == 2:
                    return self.reply(200, service.status(caller, parts[1]))
                elif len(parts) == 3 and parts[2] == "history":
                    return self.reply(200, service.history(caller, parts[1]))
                self.reply(404, {"error": "Unknown endpoint"})
        except PermissionError as exc:
            self.reply(403, {"error": str(exc)})
        except KeyError:
            self.reply(404, {"error": "Unknown workflow"})
        except (ValueError, TypeError, ValidationError) as exc:
            self.reply(400, {"error": str(exc)})
        except CoreError as exc:
            self.reply(409, {"error": exc.reply["error"]})
        except (ConnectionError, RuntimeError) as exc:
            self.reply(503, {"error": str(exc)})

    do_GET = do_POST = handle_workflow


class LocalServer(HTTPServer):
    def service_actions(self):
        if time.monotonic() >= self.next_scan:
            self.next_scan = time.monotonic() + 30
            self.service.scan_deadlines()


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--workspace", required=True)
    parser.add_argument("--state-dir", required=True)
    parser.add_argument("--office-mcp", default="office-mcp")
    parser.add_argument("--port", type=int, default=8765)
    parser.add_argument("--admin", action="append", default=[])
    args = parser.parse_args()
    token = os.environ.get("OFFICE_MCP_TOKEN")
    if not token:
        parser.error("Set OFFICE_MCP_TOKEN to the local initiator's MCP credential")
    with (Office(args.office_mcp, args.workspace, token) as owner,
          WorkflowService(args.state_dir, owner, args.admin) as service,
          LocalServer(("127.0.0.1", args.port), Handler) as server):
        server.service, server.binary, server.workspace = service, args.office_mcp, args.workspace
        server.next_scan = time.monotonic()
        print(f"http://127.0.0.1:{server.server_port}", flush=True)
        try:
            server.serve_forever()
        except KeyboardInterrupt:
            pass


if __name__ == "__main__":
    main()
