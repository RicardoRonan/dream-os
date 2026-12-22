#!/usr/bin/env bash
# Dream OS bootstrap - reproduces the theme + desktop setup.
set -euo pipefail
REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

cat <<EOF
Dream OS bootstrap
==================
Repo: $REPO

Step 1 (once, needs sudo):
  sudo bash $REPO/install/00-system-apt.sh

Step 2 (user-space, no sudo): this script

Rust control plane (optional, recommended):
  cd $REPO && just build && just install-binary
  dream --repo $REPO install all
EOF

if ! command -v just >/dev/null 2>&1; then
  cat <<EOF
Note: 'just' is not installed. Dream OS commands (just update, just doctor, ...)
need it. Install it with:  sudo apt install -y just
(or step 1 above, which installs it too).

EOF
fi

read -r -p "Run user-space phases now? [y/N] " ans
[[ "$ans" =~ ^[Yy]$ ]] || { echo "Aborted."; exit 0; }

for s in "$REPO"/install/0[1-9]-*.sh; do
  bash "$s"
done

echo
if command -v just >/dev/null 2>&1; then
  echo "Bootstrap complete. Run 'just doctor' to verify."
else
  echo "Bootstrap complete. Run 'bash $REPO/scripts/doctor.sh' to verify."
fi
