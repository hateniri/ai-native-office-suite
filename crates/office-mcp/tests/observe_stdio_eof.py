"""Measure which of six request IDs receive replies when the client closes stdin immediately."""
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

from compare_stdio import encode_message, prepare_session


def send_and_close(binary):
    with tempfile.TemporaryDirectory() as tmp:
        initialize, requests = prepare_session(Path(tmp))
        payload = b"".join(encode_message(message) for message in [initialize, *requests])
        env = os.environ.copy()
        env.pop("OFFICE_MCP_TOKEN", None)
        process = subprocess.run([binary, "--workspace", tmp], input=payload, stdout=subprocess.PIPE,
                                 env=env, timeout=60)
        ids = tuple(sorted(json.loads(line)["id"] for line in process.stdout.splitlines()))
        return process.returncode, ids


def observe(binary, workers, batches):
    outcomes = Counter()
    with ThreadPoolExecutor(max_workers=workers) as pool:
        for _ in range(batches):
            outcomes.update(pool.map(send_and_close, [binary] * workers))
    return [{"exit": code, "ids": ids, "sessions": n} for (code, ids), n in sorted(outcomes.items())]


if __name__ == "__main__":
    baseline, current = sys.argv[1:]
    for label, binary in (("baseline", baseline), ("current", current)):
        for workers, batches in ((1, 30), (4, 6)):
            print(json.dumps({"binary": label, "workers": workers, "batches": batches,
                              "outcomes": observe(binary, workers, batches)}), flush=True)
