#!/bin/bash
export DISPLAY=:99
PROFILE=${1:-/home/ethan/fb-crawler/data/fb-profile}
CHROME=$HOME/.cache/ms-playwright/chromium-1148/chrome-linux/chrome
Xvfb :99 -screen 0 1366x900x24 -ac &
sleep 2
x11vnc -display :99 -rfbport 5900 -localhost -forever -shared -nopw -quiet &
websockify --web /usr/share/novnc 127.0.0.1:6080 localhost:5900 &
"$CHROME" --user-data-dir="$PROFILE" --no-first-run --no-default-browser-check --no-sandbox --disable-dev-shm-usage --start-maximized --window-size=1366,900 https://www.facebook.com/ &
wait
