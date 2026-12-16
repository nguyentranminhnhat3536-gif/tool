#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"

echo "============================================"
echo " Nuôi Kênh Facebook Pro — installer"
echo "============================================"

if ! command -v python3 >/dev/null 2>&1; then
  echo "Python3 not found. Install Python 3.10+ first."
  exit 1
fi

python3 -m venv .venv
# shellcheck disable=SC1091
source .venv/bin/activate
python -m pip install --upgrade pip
pip install -r requirements.txt

echo ""
echo "Graph API mode does NOT require Playwright browsers."
echo "Optional (only if you enable browser automation later):"
echo "  playwright install chromium"
echo ""
echo "Done. Run: ./run.sh   or   streamlit run app.py"
