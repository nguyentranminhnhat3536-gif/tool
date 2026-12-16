#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"

if [ -f .venv/bin/activate ]; then
  # shellcheck disable=SC1091
  source .venv/bin/activate
fi

echo "Starting Nuôi Kênh Facebook Pro → http://localhost:8501"
exec python -m streamlit run app.py --server.headless true
