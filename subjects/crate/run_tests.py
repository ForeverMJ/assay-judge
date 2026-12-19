"""Inside the sandbox: run each test executable from its package folder; exit 1 at the first failure."""
import json, subprocess, sys
work = sys.argv[1]
for exe, root in json.load(open(f"{work}/manifest.json")):
    r = subprocess.run([f"{work}/{exe}", "-q", "--test-threads=2"], cwd=f"/w/{root}", capture_output=True, text=True)
    if r.returncode != 0:
        print(exe, (r.stdout + r.stderr)[-1500:])
        sys.exit(1)
