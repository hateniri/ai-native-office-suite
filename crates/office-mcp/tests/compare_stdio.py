"""Compare the six no-plugin stdio replies of two office-mcp binaries, including their wire bytes."""
import asyncio
import hashlib
import json
import os
from pathlib import Path
import shutil
import sys
import tempfile

from stdio import FIXTURES, GOLDEN, TOOLS


def encode_message(message):
    return (json.dumps({"jsonrpc": "2.0", **message}) + "\n").encode()


async def read_batch(process, messages):
    pending = {message["id"] for message in messages if "id" in message}
    for message in messages:
        process.stdin.write(encode_message(message))
    await process.stdin.drain()
    replies = {}
    while pending:
        line = await process.stdout.readline()
        if not line:
            raise EOFError(f"office-mcp closed stdout before replying to {sorted(pending)}")
        reply = json.loads(line)
        request_id = reply.get("id")
        assert request_id in pending and "result" in reply, reply
        pending.remove(request_id)
        replies[request_id] = line
    return replies


def prepare_session(root):
    initialize = {
        "id": 1, "method": "initialize",
        "params": {"protocolVersion": "2025-11-25", "capabilities": {},
                   "clientInfo": {"name": "stdio-comparison", "version": "1"}},
    }
    requests = [
        {"method": "notifications/initialized"},
        {"id": 2, "method": "tools/list", "params": {}},
        {"id": 3, "method": "tools/call", "params": {"name": "office_get_capabilities", "arguments": {}}},
    ]
    for request_id, name in enumerate(GOLDEN, 4):
        shutil.copyfile(FIXTURES / name, root / name)
        requests.append({"id": request_id, "method": "tools/call",
                         "params": {"name": "file_read_meta", "arguments": {"path": name}}})
    return initialize, requests


async def capture(binary):
    with tempfile.TemporaryDirectory() as tmp:
        initialize, requests = prepare_session(Path(tmp))
        env = os.environ.copy()
        env.pop("OFFICE_MCP_TOKEN", None)
        process = await asyncio.create_subprocess_exec(
            binary, "--workspace", tmp, env=env, stdin=asyncio.subprocess.PIPE, stdout=asyncio.subprocess.PIPE,
        )
        try:
            replies = await asyncio.wait_for(read_batch(process, [initialize]), timeout=60)
            replies.update(await asyncio.wait_for(read_batch(process, requests), timeout=60))
            process.stdin.close()
            extra, _ = await asyncio.wait_for(process.communicate(), timeout=15)
            assert process.returncode == 0 and not extra, (process.returncode, extra)
        finally:
            if process.returncode is None:
                process.kill()
                await process.wait()

    tools = json.loads(replies[2])["result"]["tools"]
    assert len(tools) == len(TOOLS) and {tool["name"] for tool in tools} == TOOLS.keys()
    capabilities = json.loads(replies[3])["result"]["structuredContent"]
    assert not any("plugin" in key for key in capabilities), capabilities
    for request_id, digest in enumerate(GOLDEN.values(), 4):
        assert json.loads(replies[request_id])["result"]["structuredContent"]["content_hash"] == "sha256:" + digest
    return b"".join(replies[i] for i in sorted(replies))


if __name__ == "__main__":
    baseline_binary, current_binary = sys.argv[1:]
    baseline = asyncio.run(capture(baseline_binary))
    current = asyncio.run(capture(current_binary))
    assert current == baseline, "stdio reply bytes differ"
    print(f"6 replies, {len(TOOLS)} tools, {len(GOLDEN)} fixture hashes, {len(current)} bytes, "
          f"sha256 {hashlib.sha256(current).hexdigest()}")
