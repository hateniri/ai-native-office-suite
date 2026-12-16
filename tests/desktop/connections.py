"""Count actual connect destinations in the native Linux E2E's strace."""

import collections
import ipaddress
import json
import re
import sys
from pathlib import Path


def verify(trace):
    counts = collections.Counter()
    outside = []
    for line in trace.splitlines():
        if "connect(" not in line:
            continue
        family = re.search(r"sa_family=(AF_[A-Z0-9]+)", line)
        if not family:
            outside.append(line)
            continue
        family = family[1]
        counts[family] += 1
        if family == "AF_UNIX":
            continue
        address = re.search(r'(?:inet_addr\(|inet_pton\(AF_INET6,\s*)"([^"]+)"', line)
        if family in ("AF_INET", "AF_INET6") and address:
            ip = ipaddress.ip_address(address[1].split("%")[0])
            if ip.is_loopback or (
                getattr(ip, "ipv4_mapped", None) and ip.ipv4_mapped.is_loopback
            ):
                continue
        outside.append(line)
    assert counts, "empty connect trace"
    return dict(families=counts, external_count=len(outside), external=outside)


if __name__ == "__main__":
    result = verify(Path(sys.argv[1]).read_text(errors="replace"))
    Path(sys.argv[2]).write_text(json.dumps(result, indent=2) + "\n")
    assert not result["external"], result["external"][:8]
