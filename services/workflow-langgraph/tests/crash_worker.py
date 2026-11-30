"""Process barrier around a real MCP call. The parent kills or releases us."""

import json
import os
import sys

from workflow_service.mcp import Office
from workflow_service.service import WorkflowService


def barrier(label, receipt=None):
    print(json.dumps({"barrier": label, "receipt": receipt}), flush=True)
    if sys.stdin.readline().strip() != "continue":
        raise EOFError("Test parent disconnected")


class ObservedOffice(Office):
    phase = ""
    reads = 0

    def call(self, name, **args):
        if name == "file_read_meta":
            self.reads += 1
            if self.phase == "in_aggregate" and self.reads == 1:
                barrier(self.phase)
            if self.phase == "before_verify" and self.reads == 2:
                barrier(self.phase)
        if name == "workflow_approve" and self.phase in ("before_core_vote", "after_stale_cancel"):
            barrier(self.phase)
        reply = super().call(name, **args)
        if (name, self.phase) in {("signing_request", "after_send"), ("signing_sign", "after_agree")}:
            barrier(self.phase, reply["evidence"])
        if name == "workflow_approve" and self.phase == "after_core_commit":
            barrier(self.phase, reply["result"])
        if name == "workflow_cancel" and self.phase == "after_stale_cancel":
            barrier("core_cancelled", reply["workflow_id"])
        return reply


def main():
    binary, root, directory, wf, phase = sys.argv[1:]
    with (ObservedOffice(binary, root, os.environ["TEST_OWNER"]) as owner,
          ObservedOffice(binary, root, os.environ["TEST_REVIEWER"]) as reviewer,
          WorkflowService(directory, owner) as service):
        owner.phase = reviewer.phase = phase
        p = service.status(reviewer, wf)["pending"]
        if "TEST_RESPONSE" in os.environ:
            args = json.loads(os.environ["TEST_RESPONSE"])
        else:
            args = {"decision": "approve", "step_id": p["step_id"], "round": p["round"],
                    "content_hash_seen": p["content_hash"], "idempotency_key": "last-vote"}
        result = service.respond(reviewer, wf, **args)
        print(json.dumps(result), flush=True)


if __name__ == "__main__":
    main()
