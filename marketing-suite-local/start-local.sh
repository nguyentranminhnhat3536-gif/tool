#!/usr/bin/env bash
# ==============================================================================
# Khoi dong Marketing Suite + AI Pool Router o che do Local (WSL2 / Linux)
# ==============================================================================
set -euo pipefail

APP_DIR="$HOME/marketing-suite"
AI_POOL_DIR="$HOME/ai-pool"
FANPAGE_DIR="$HOME/nuoi-fanpage"
LOG_DIR="$APP_DIR/logs"
mkdir -p "$LOG_DIR"

# Dung cac tien trinh cu neu dang chay
bash "$APP_DIR/stop-local.sh" >/dev/null 2>&1 || true

# Don dep file lock Chrome cu truoc khi chay
find "$HOME/fb-crawler/data" "$APP_DIR/acc-manager/profiles" \
  -maxdepth 3 \( -name "SingletonLock" -o -name "SingletonSocket" -o -name "SingletonCookie" \) \
  -delete 2>/dev/null || true

# 1. Khoi dong AI Pool Router (port 18720 - Muse Router)
if [ -f "$AI_POOL_DIR/router.py" ]; then
  echo "[1/3] Dang khoi dong AI Pool Router (127.0.0.1:18720)..."
  (
    cd "$AI_POOL_DIR"
    if [ -f "$AI_POOL_DIR/.env" ]; then
      set -a
      # shellcheck disable=SC1091
      source "$AI_POOL_DIR/.env"
      set +a
    fi
    export AI_POOL_FILE="$APP_DIR/data/ai-pool.json"
    export AI_POOL_PORT=18720
    nohup python3 "$AI_POOL_DIR/router.py" > "$LOG_DIR/ai-pool.log" 2>&1 &
    echo $! > "$LOG_DIR/ai-pool.pid"
  )
fi

# 2. Khoi dong Nuoi Fanpage Graph API Bridge (port 18725 - song song theo tung acc)
if [ -f "$FANPAGE_DIR/suite_bridge.py" ]; then
  echo "[2/3] Dang khoi dong Nuoi Fanpage Graph API Bridge (127.0.0.1:18725)..."
  (
    cd "$FANPAGE_DIR"
    export FB_DATA_DIR="$APP_DIR/data/fanpage"
    export FANPAGE_PORT=18725
    export FANPAGE_AUTO_SCHEDULER=1
    nohup python3 "$FANPAGE_DIR/suite_bridge.py" > "$LOG_DIR/nuoi-fanpage.log" 2>&1 &
    echo $! > "$LOG_DIR/nuoi-fanpage.pid"
  )
fi

# 3. Khoi dong Marketing Suite Panel (port 3462)
echo "[3/3] Dang khoi dong Marketing Suite Panel (127.0.0.1:3462)..."
(
  cd "$APP_DIR"
  export PORT=3462
  export PANEL_DATA="$APP_DIR/data"
  export PANEL_TOKEN_FILE="$APP_DIR/.token"
  export CRAWLER_BIN="$HOME/fb-group-crawler/fb-group-crawler"
  export WEB_BIN="$HOME/web-crawler/web-crawler"
  export SEO_BIN="$HOME/seo-tool/seo-tool"
  export WARM_BIN="$APP_DIR/warm-engage"
  export POSTER_BIN="$APP_DIR/seed-poster"
  export GROUP_FINDER_BIN="$APP_DIR/group-finder"
  export FARM_API="$APP_DIR/acc-manager/farm_api.py"
  export COMPANY_PY="$APP_DIR/company_crawler.py"
  export SEO_PRO_PY="$APP_DIR/seo_suite_pro.py"
  export WP_SEO_PY="$APP_DIR/wp_seo_autofix.py"
  export BACKLINK_PY="$APP_DIR/backlink_manager.py"
  export SEO_COMPARE_PY="$APP_DIR/seo_competitor.py"
  export GSHEET_SYNC_PY="$APP_DIR/gsheet_sync.py"
  export GSHEET_CODE_GS="$APP_DIR/Code.gs"
  nohup xvfb-run -a "$APP_DIR/marketing-suite" > "$LOG_DIR/marketing-suite.log" 2>&1 &
  echo $! > "$LOG_DIR/marketing-suite.pid"
)


# 4. Khoi dong HeyBay 3-IP Continuous Autopilot (Seeding + Tuong tac tu nhien + 2 Acc Cao B2B)
if [ -f "$APP_DIR/heybay_autopilot.py" ]; then
  echo "[4/4] Dang khoi dong HeyBay 3-IP Continuous Autopilot..."
  (
    cd "$APP_DIR"
    export APP_DIR="$APP_DIR"
    export PANEL_DATA="$APP_DIR/data"
    export PANEL_TOKEN_FILE="$APP_DIR/.token"
    export PORT=3462
    nohup python3 "$APP_DIR/heybay_autopilot.py" loop > "$LOG_DIR/heybay-autopilot.log" 2>&1 &
    echo $! > "$LOG_DIR/heybay-autopilot.pid"
  )
fi

sleep 2

TOKEN="$(cat "$APP_DIR/.token" 2>/dev/null || echo '')"
echo ""
if pgrep -f "$APP_DIR/marketing-suite" >/dev/null 2>&1; then
  echo "============================================================"
  echo "  MARKETING SUITE DANG CHAY!"
  echo "============================================================"
  echo "Mo tren trinh duyet Windows:"
  echo "  http://localhost:3462/?token=${TOKEN}"
  echo ""
  echo "Xem log:"
  echo "  tail -f ~/marketing-suite/logs/marketing-suite.log"
  echo "  tail -f ~/marketing-suite/logs/ai-pool.log"
  echo ""
  echo "Dung tool:"
  echo "  bash ~/stop-local.sh"
  echo "============================================================"
else
  echo "[LOI] Marketing Suite khong khoi dong duoc. Xem log ben duoi:"
  tail -n 30 "$LOG_DIR/marketing-suite.log" 2>/dev/null || true
  exit 1
fi
