"""Back-to-back send-throughput runs, alternating PHP and Rust.

The campaign send test runs at the very end of each image's long scenario run,
and Mailpit's message store accumulates every message the earlier runs sent,
which slows both images (in-session: 326 s PHP, 291 s Rust). This script
measures the two images alternately with a fresh Mailpit for every run, so the
reported numbers are not an artefact of whose run came second.

    python3 bench/sendonly.py      # writes bench/results/send-clean.json
"""

import json
import sys
import time

sys.path.insert(0, "bench")
import bench

original_purge = bench.purge_mailpit


def fresh_mailpit() -> None:
    """Recreate the Mailpit container, then verify it is empty."""
    bench.compose(None, "rm", "-s", "-f", "mailpit")
    bench.compose(None, "up", "-d", "mailpit")
    time.sleep(5)
    original_purge()


bench.purge_mailpit = fresh_mailpit

results = []
for app in ("php", "rust", "rust", "php"):
    data = bench.measure_send(app)
    print(app, json.dumps(data), flush=True)
    results.append(data)

json.dump(results, open("bench/results/send-clean.json", "w"), indent=2)
