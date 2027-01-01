"""Whether every job has succeeded: reads the JSON of `needs`. One that was cancelled or skipped has not."""
import json
import sys

needs = json.load(sys.stdin)
bad = [f"{name}: {job.get('result', 'no result')}" for name, job in needs.items() if job.get("result") != "success"]
if not needs:
    bad = ["no job has run"]
print("\n".join(bad or ["all green"]))
sys.exit(1 if bad else 0)
