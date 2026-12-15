#!/usr/bin/env bash
# Build the web bundle and serve it with the Nextcloud pass-through (D-0058).
#   run-web [--release]      (the dev shell command; or scripts/dev-web.sh)
# KSIC_NEXTCLOUD_URL=https://cloud.example.com  enables /dav/ (the page's Nextcloud);
# KSIC_WEB_PORT=8765 is the default port. Ctrl-C stops it.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
./scripts/build-web.sh "$@"
exec python3 scripts/dev-serve.py
