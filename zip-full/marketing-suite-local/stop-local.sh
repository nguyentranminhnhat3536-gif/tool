#!/usr/bin/env bash
# ==============================================================================
# Dung Marketing Suite va AI Pool Router
# ==============================================================================
APP_DIR="$HOME/marketing-suite"
LOG_DIR="$APP_DIR/logs"

for svc in marketing-suite ai-pool nuoi-fanpage; do
  if [ -f "$LOG_DIR/$svc.pid" ]; then
    PID="$(cat "$LOG_DIR/$svc.pid" 2>/dev/null || true)"
    if [ -n "$PID" ] && kill -0 "$PID" 2>/dev/null; then
      kill "$PID" 2>/dev/null || true
    fi
    rm -f "$LOG_DIR/$svc.pid"
  fi
done

pkill -f "$APP_DIR/marketing-suite" 2>/dev/null || true
pkill -f "$HOME/ai-pool/router.py" 2>/dev/null || true
pkill -f "$HOME/nuoi-fanpage/suite_bridge.py" 2>/dev/null || true
pkill -f "xvfb-run.*marketing-suite" 2>/dev/null || true
pkill -f "Xvfb :" 2>/dev/null || true
echo "Da dung Marketing Suite, AI Pool Router va Nuoi Fanpage Bridge."

pkill -f "heybay_autopilot.py" >/dev/null 2>&1 || true
