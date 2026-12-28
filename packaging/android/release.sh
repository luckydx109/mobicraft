#!/usr/bin/env bash
# Build the APK people download, with its checksum and the note the app's Update reads.
#
#   packaging/android/release.sh "First thing that is new" "Second thing"
#
# The version name is apps/mobicraft/Cargo.toml's; the version code is one more than the last
# release's. Needs what build-apk.sh needs.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT"
NOTE=download/version.json
last="$(sed -n 's/.*"versionCode": *\([0-9]*\).*/\1/p' "$NOTE")"
export VERSION_CODE="${VERSION_CODE:-$((last + 1))}"
VERSION_NAME="$(sed -n 's/^version = "\(.*\)"/\1/p' apps/mobicraft/Cargo.toml | head -1)"
export VERSION_NAME
packaging/android/build-apk.sh download/Mobicraft.apk
(cd download && sha256sum Mobicraft.apk > Mobicraft.apk.sha256)
python3 - "$NOTE" "$@" <<'PY'
import json, os, subprocess, sys
sha = open("download/Mobicraft.apk.sha256").read().split()[0]
upstream = subprocess.run(["git", "log", "-1", "--format=%s", "upstream"], capture_output=True, text=True).stdout.strip()
note = {
    "versionCode": int(os.environ["VERSION_CODE"]),
    "versionName": os.environ["VERSION_NAME"],
    "effectcraft": upstream.removeprefix("EffectCraft "),
    "apk": "https://raw.githubusercontent.com/luckydx109/mobicraft/main/download/Mobicraft.apk",
    "size": os.path.getsize("download/Mobicraft.apk"),
    "sha256": sha,
    "notes": sys.argv[2:],
}
open(sys.argv[1], "w").write(json.dumps(note, indent=2, ensure_ascii=False) + "\n")
PY
echo "Mobicraft $VERSION_NAME (version code $VERSION_CODE)"
