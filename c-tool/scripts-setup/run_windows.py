"""Chạy cùng lúc Acc Manager PC (3470) + AI Pool Router (18720) trực tiếp trên Windows."""
from __future__ import annotations

import os
import signal
import socket
import subprocess
import sys
import threading
import time
import urllib.request
import webbrowser
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1] / "marketing-suite-local"
ACCM_DIR = ROOT / "marketing-suite" / "acc-manager"
AIPOOL_DIR = ROOT / "ai-pool"


def port_open(port: int) -> bool:
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
        s.settimeout(0.4)
        return s.connect_ex(("127.0.0.1", port)) == 0


def stream_logs(prefix: str, proc: subprocess.Popen) -> None:
    assert proc.stdout is not None
    for line in proc.stdout:
        print(f"[{prefix}] {line}", end="", flush=True)


def wait_http(url: str, timeout: float = 8.0) -> bool:
    end = time.time() + timeout
    while time.time() < end:
        try:
            with urllib.request.urlopen(url, timeout=1.5) as r:
                if r.status == 200:
                    return True
        except Exception:
            time.sleep(0.25)
    return False


def panel_token() -> str:
    f = ACCM_DIR / "data" / "panel-token.txt"
    for _ in range(20):
        if f.exists():
            return f.read_text(encoding="utf-8").strip()
        time.sleep(0.2)
    return ""


def main() -> int:
    for directory in (ACCM_DIR, AIPOOL_DIR):
        if not directory.is_dir():
            print(f"Khong tim thay thu muc: {directory}", file=sys.stderr)
            return 1

    auto_open = "--open" in sys.argv[1:]
    procs: list[tuple[str, subprocess.Popen]] = []

    if port_open(18720):
        print("[AI-POOL] Cong 18720 dang chay san.", flush=True)
    else:
        env = dict(os.environ)
        env["AI_POOL_FILE"] = str(ROOT / "marketing-suite" / "data" / "ai-pool.json")
        p = subprocess.Popen(
            [sys.executable, "-u", "router.py"],
            cwd=str(AIPOOL_DIR),
            env=env,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            text=True,
        )
        procs.append(("AI-POOL", p))
        threading.Thread(target=stream_logs, args=("AI-POOL", p), daemon=True).start()

    if port_open(3470):
        print("[ACC-MGR] Cong 3470 dang chay san.", flush=True)
    else:
        p = subprocess.Popen(
            [sys.executable, "-u", "-m", "acc_manager.panel"],
            cwd=str(ACCM_DIR),
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            text=True,
        )
        procs.append(("ACC-MGR", p))
        threading.Thread(target=stream_logs, args=("ACC-MGR", p), daemon=True).start()

    ok_pool = wait_http("http://127.0.0.1:18720/healthz")
    tok = panel_token()
    ok_acc = wait_http(f"http://127.0.0.1:3470/api/health?token={tok}") if tok else False

    url = f"http://127.0.0.1:3470/?token={tok}" if tok else "http://127.0.0.1:3470"
    print("", flush=True)
    print("============================================================", flush=True)
    print(f" Acc Manager PC : {'OK' if ok_acc else 'LOI'} -> {url}", flush=True)
    print(f" AI Pool Router : {'OK' if ok_pool else 'LOI'} -> http://127.0.0.1:18720/pool/status", flush=True)
    print(" Nhan Ctrl+C hoac dong cua so nay de dung ca 2 dich vu.", flush=True)
    print("============================================================", flush=True)

    if auto_open and ok_acc:
        webbrowser.open(url)

    if not procs:
        return 0

    def shutdown(*_args):
        for _, p in procs:
            if p.poll() is None:
                p.terminate()
        for _, p in procs:
            try:
                p.wait(timeout=3)
            except Exception:
                p.kill()
        os._exit(0)

    signal.signal(signal.SIGINT, shutdown)
    if hasattr(signal, "SIGTERM"):
        signal.signal(signal.SIGTERM, shutdown)

    try:
        while any(p.poll() is None for _, p in procs):
            time.sleep(0.5)
    except KeyboardInterrupt:
        shutdown()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
