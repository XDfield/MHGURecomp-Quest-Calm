#!/usr/bin/env python3
"""Build the GitHub Release mod zip.

Output: dist/MHGURecomp-Quest-Calm_v<VERSION>.zip
Contents:
  MHGU_QuestCalm/romfs/nativeNX/plugins/mhgu_quest_calm.nro
  MHGU_QuestCalm/README.md
  MHGU_QuestCalm/LICENSE
"""
from pathlib import Path
from zipfile import ZIP_DEFLATED, ZipFile
import hashlib
import json

ROOT = Path(__file__).resolve().parent.parent
VERSION = "0.1.0"
NRO = ROOT / "release" / "mhgu_quest_calm.nro"
EXPECTED = "c5f94d92df4fb83cfd3305be48591f33eecfdf417f3c52ea65974f0645d28ed4"
MOD_DIR = "MHGURecomp-Quest-Calm"


def main():
    assert NRO.is_file(), "release/mhgu_quest_calm.nro missing"
    got = hashlib.sha256(NRO.read_bytes()).hexdigest()
    if EXPECTED != "PENDING_NRO_SHA256":
        assert got == EXPECTED, f"NRO hash mismatch: {got}"
    out = ROOT / "dist" / f"MHGURecomp-Quest-Calm_v{VERSION}.zip"
    out.parent.mkdir(parents=True, exist_ok=True)
    entries = {
        MOD_DIR + "/romfs/nativeNX/plugins/mhgu_quest_calm.nro": NRO,
        MOD_DIR + "/README.md": ROOT / "README.md",
        MOD_DIR + "/LICENSE": ROOT / "LICENSE",
    }
    with ZipFile(out, "w", ZIP_DEFLATED) as z:
        for name, src in entries.items():
            z.write(src, name)
    with ZipFile(out) as z:
        assert z.testzip() is None
        assert set(z.namelist()) == set(entries)
        for name, src in entries.items():
            assert z.read(name) == src.read_bytes()
    report = {
        "zip": str(out),
        "bytes": out.stat().st_size,
        "sha256": hashlib.sha256(out.read_bytes()).hexdigest(),
        "nro_sha256": got,
        "entries": list(entries),
    }
    print(json.dumps(report, indent=2))


if __name__ == "__main__":
    main()
