"""Pack the test executables named in cargo's JSON output into one deterministic tar: pack.py SLOT OUTPUT."""
import io, json, sys, tarfile
from pathlib import Path
slot, out = Path(sys.argv[1]), Path(sys.argv[2])
tests = []
for line in (slot / ".build.json").read_text().splitlines():
    try: m = json.loads(line)
    except ValueError: continue
    if m.get("reason") == "compiler-artifact" and m.get("executable") and m.get("profile", {}).get("test"):
        rel = Path(m["executable"]).relative_to("/w")
        root = str(Path(m["manifest_path"]).parent.relative_to("/w"))
        tests.append((str(rel), root))
tests.sort()
with tarfile.open(out, "w", format=tarfile.PAX_FORMAT) as tar:
    manifest = json.dumps(tests).encode()
    for name, data in [("manifest.json", manifest)] + [(r, (slot / r).read_bytes()) for r, _ in tests]:
        info = tarfile.TarInfo(name); info.size = len(data); info.mode = 0o755; info.mtime = 0
        tar.addfile(info, io.BytesIO(data))
