#!/usr/bin/env python3
"""Check the command ids in surface-map.json against an EffectCraft source tree.

    python3 design/mobile/tools/check_surface_map.py [effectcraft_dir]

Fails when a mapped command id no longer exists in the engine. Run it after every EffectCraft
update: a failure names the control to rewire. (check_touch.js fails when a button is not mapped.)
"""
import json, re, sys
from pathlib import Path

HERE = Path(__file__).resolve().parent.parent
root = Path(sys.argv[1]) if len(sys.argv) > 1 else HERE.parent.parent
spec = json.loads((HERE / "surface-map.json").read_text(encoding="utf-8"))
engine = "\n".join(p.read_text(encoding="utf-8") for p in (root / "crates/engine/src").rglob("*.rs") if not p.name.startswith("tests"))
known = set(re.findall(r'"([a-zA-Z0-9]+(?:\.[a-zA-Z0-9]+)+)"', engine)) | set(re.findall(r"\| ([a-zA-Z0-9]+(?:\.[a-zA-Z0-9]+)+)", engine))
bad = []
for where in ("actions", "gestures"):
    bad += [f"{where[:-1]} `{k}`: EffectCraft has no command `{c}`" for k, ids in spec[where].items() for c in ids if c not in known]
print("\n".join(bad) or f"surface map: ok ({len(spec['actions'])} actions, {len(spec['gestures'])} gestures)")
sys.exit(bool(bad))
