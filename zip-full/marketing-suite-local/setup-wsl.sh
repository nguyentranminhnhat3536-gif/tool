#!/usr/bin/env bash
# ==============================================================================
# Marketing Suite — Cài đặt chạy Local trên Windows (qua WSL2 Ubuntu 24.04+)
# ==============================================================================
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
TARGET_HOME="$HOME"

echo "============================================================"
echo "  CAI DAT MARKETING SUITE LOCAL (WSL2 / UBUNTU 24.04+)"
echo "============================================================"
echo "Thu muc goi giai nen : $SCRIPT_DIR"
echo "Thu muc cai dat      : $TARGET_HOME"
echo ""

# Canh bao neu $HOME nam tren /mnt/c (hiem gap nhung kiem tra cho chac)
case "$TARGET_HOME" in
  /mnt/*)
    echo "[LOI] HOME dang nam tren o dia Windows (/mnt/...). Hay chay trong Ubuntu WSL binh thuong."
    exit 1
    ;;
esac

echo "[1/5] Cai dat cac goi he thong can thiet (xvfb, python3, requests, curl, fonts)..."
sudo apt-get update -y
sudo apt-get install -y \
  xvfb xauth curl wget ca-certificates gnupg \
  python3 python3-pip python3-requests python3-venv \
  fonts-liberation fonts-noto-color-emoji \
  libnss3 libatk1.0-0 libatk-bridge2.0-0 libcups2 libdrm2 \
  libxkbcommon0 libxcomposite1 libxdamage1 libxfixes3 libxrandr2 \
  libgbm1 libasound2t64 2>/dev/null || \
sudo apt-get install -y \
  xvfb xauth curl wget ca-certificates gnupg \
  python3 python3-pip python3-requests python3-venv \
  fonts-liberation fonts-noto-color-emoji \
  libnss3 libatk1.0-0 libatk-bridge2.0-0 libcups2 libdrm2 \
  libxkbcommon0 libxcomposite1 libxdamage1 libxfixes3 libxrandr2 \
  libgbm1 libasound2

echo ""
echo "[2/5] Kiem tra & cai dat Google Chrome / Chromium (tranh loi Snap tren WSL2)..."
if command -v google-chrome-stable >/dev/null 2>&1; then
  CHROME_BIN="$(command -v google-chrome-stable)"
  echo "  -> Da co san: $CHROME_BIN"
elif command -v chromium >/dev/null 2>&1; then
  CHROME_BIN="$(command -v chromium)"
  echo "  -> Da co san: $CHROME_BIN"
else
  echo "  -> Dang tai Google Chrome (.deb) de chay on dinh tren WSL2..."
  TMP_DEB="/tmp/google-chrome-stable_current_amd64.deb"
  wget -q --show-progress -O "$TMP_DEB" "https://dl.google.com/linux/direct/google-chrome-stable_current_amd64.deb"
  sudo apt-get install -y "$TMP_DEB"
  rm -f "$TMP_DEB"
  CHROME_BIN="$(command -v google-chrome-stable)"
fi

if [ ! -e /usr/local/bin/chromium ] && [ -n "${CHROME_BIN:-}" ]; then
  sudo ln -sf "$CHROME_BIN" /usr/local/bin/chromium
  echo "  -> Da tao symlink /usr/local/bin/chromium -> $CHROME_BIN"
fi

echo ""
echo "[3/5] Sao chep du an, du lieu va profile vao $TARGET_HOME..."
for dir in marketing-suite ai-pool fb-crawler fb-uploads; do
  if [ -d "$SCRIPT_DIR/$dir" ]; then
    echo "  -> Copy $dir ..."
    mkdir -p "$TARGET_HOME/$dir"
    cp -a "$SCRIPT_DIR/$dir/." "$TARGET_HOME/$dir/"
  fi
done

if [ -d "$SCRIPT_DIR/src" ]; then
  echo "  -> Copy ma nguon Rust vao $TARGET_HOME/marketing-suite-sources ..."
  mkdir -p "$TARGET_HOME/marketing-suite-sources"
  cp -a "$SCRIPT_DIR/src/." "$TARGET_HOME/marketing-suite-sources/"
fi

# Dam bao quyen thuc thi cho cac binary va script
chmod +x \
  "$TARGET_HOME/marketing-suite/marketing-suite" \
  "$TARGET_HOME/marketing-suite/fb-group-crawler" \
  "$TARGET_HOME/marketing-suite/group-finder" \
  "$TARGET_HOME/marketing-suite/seo-tool" \
  "$TARGET_HOME/marketing-suite/warm-engage" \
  "$TARGET_HOME/marketing-suite/seed-poster" \
  "$TARGET_HOME/marketing-suite/web-crawler" \
  "$TARGET_HOME/marketing-suite/"*.sh 2>/dev/null || true

if [ -f "$TARGET_HOME/marketing-suite/.token" ]; then
  chmod 600 "$TARGET_HOME/marketing-suite/.token"
fi

# Tao thu muc & symlink cho cac binary con ma marketing-suite goi toi
mkdir -p "$TARGET_HOME/fb-group-crawler" "$TARGET_HOME/web-crawler" "$TARGET_HOME/seo-tool" "$TARGET_HOME/marketing-suite/logs"
ln -sf "$TARGET_HOME/marketing-suite/fb-group-crawler" "$TARGET_HOME/fb-group-crawler/fb-group-crawler"
ln -sf "$TARGET_HOME/marketing-suite/web-crawler" "$TARGET_HOME/web-crawler/web-crawler"
ln -sf "$TARGET_HOME/marketing-suite/seo-tool" "$TARGET_HOME/seo-tool/seo-tool"

# Copy script start/stop ra ca $HOME va $HOME/marketing-suite
cp -f "$SCRIPT_DIR/start-local.sh" "$TARGET_HOME/start-local.sh"
cp -f "$SCRIPT_DIR/stop-local.sh" "$TARGET_HOME/stop-local.sh"
cp -f "$SCRIPT_DIR/start-local.sh" "$TARGET_HOME/marketing-suite/start-local.sh"
cp -f "$SCRIPT_DIR/stop-local.sh" "$TARGET_HOME/marketing-suite/stop-local.sh"
chmod +x "$TARGET_HOME/start-local.sh" "$TARGET_HOME/stop-local.sh" \
         "$TARGET_HOME/marketing-suite/start-local.sh" "$TARGET_HOME/marketing-suite/stop-local.sh"

echo ""
echo "[4/5] Tuong thich duong dan /home/ethan & don dep lockfile Chrome..."
if [ "$TARGET_HOME" != "/home/ethan" ]; then
  if [ ! -e /home/ethan ]; then
    sudo ln -s "$TARGET_HOME" /home/ethan
    echo "  -> Da tao symlink /home/ethan -> $TARGET_HOME (de giu nguyen moi duong dan trong binary)."
  elif [ -L /home/ethan ]; then
    echo "  -> Symlink /home/ethan da ton tai: $(readlink -f /home/ethan)"
  else
    echo "  [LUU Y] /home/ethan da ton tai va khong phai symlink. Neu user WSL cua ban khong phai 'ethan', hay kiem tra lai duong dan profile."
  fi
fi

# Go bo cac file khoa Chrome cu de tranh loi "profile in use"
find "$TARGET_HOME/fb-crawler/data" "$TARGET_HOME/marketing-suite/acc-manager/profiles" \
  -maxdepth 3 \( -name "SingletonLock" -o -name "SingletonSocket" -o -name "SingletonCookie" \) \
  -delete 2>/dev/null || true

echo ""
echo "[5/5] Kiem tra tuong thich binary..."
if "$TARGET_HOME/marketing-suite/marketing-suite" --help >/dev/null 2>&1 || true; then
  echo "  -> Kiem tra xong."
fi

TOKEN="$(cat "$TARGET_HOME/marketing-suite/.token" 2>/dev/null || echo '')"
echo ""
echo "============================================================"
echo "  CAI DAT THANH CONG!"
echo "============================================================"
echo "De khoi dong tool, chay lenh:"
echo "  bash ~/start-local.sh"
echo ""
echo "De dung tool, chay lenh:"
echo "  bash ~/stop-local.sh"
echo ""
if [ -n "$TOKEN" ]; then
  echo "Sau khi khoi dong, mo trinh duyet Chrome tren Windows va vao:"
  echo "  http://localhost:3462/?token=${TOKEN}"
fi
echo "============================================================"
