"""Marketing Suite Desktop App Launcher (1-click, silent, no CMD window).

- Neu Marketing Suite (3462) dang chay: mo ngay cua so app Chrome.
- Neu chua chay: hien man hinh cho gon dep, tu bat WSL2 Ubuntu (ethan),
  chay ~/start-local.sh (ca Panel 3462 + AI Pool 18720), giu WSL2 song ngam,
  bat icon khay he thong (System Tray), roi mo giao dien app.
"""
from __future__ import annotations

import errno
import msvcrt
import re
import socket
import subprocess
import sys
import threading
import time
import urllib.request
import webbrowser
from pathlib import Path

APP_DIR = Path(__file__).resolve().parent
TOKEN_CACHE = APP_DIR / "token.txt"
KEEPALIVE_PID = APP_DIR / "keepalive.pid"
START_LOCK = APP_DIR / "starting.lock"
TRAY_PS1 = APP_DIR / "tray.ps1"
ICON_PATH = APP_DIR / "marketing-suite.ico"

DISTRO = "Ubuntu"
WSL_USER = "ethan"
PORT_SUITE = 3462
PORT_POOL = 18720
KEEPALIVE_COMMAND = ["wsl.exe", "-d", DISTRO, "-u", WSL_USER, "--", "sleep", "infinity"]

NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0x08000000)
NEW_GROUP = getattr(subprocess, "CREATE_NEW_PROCESS_GROUP", 0x00000200)

CHROME_PATHS = [
    r"C:\Program Files\Google\Chrome\Application\chrome.exe",
    r"C:\Program Files (x86)\Google\Chrome\Application\chrome.exe",
    r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
    r"C:\Program Files\Microsoft\Edge\Application\msedge.exe",
]


def port_listening(port: int) -> bool:
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
        s.settimeout(0.35)
        return s.connect_ex(("127.0.0.1", port)) == 0


def http_ok(url: str, timeout: float = 2.0) -> bool:
    try:
        with urllib.request.urlopen(url, timeout=timeout) as r:
            return r.status == 200
    except Exception:
        return False


def keepalive_running(pid: int, *, stop: bool = False) -> bool:
    if not 0 < pid <= 0x7FFFFFFF:
        return False
    expected = re.escape(subprocess.list2cmdline(KEEPALIVE_COMMAND[1:]))
    action = "$process.Kill()" if stop else ""
    # Keep the Windows process handle open through validation and termination.
    script = rf"""
$ErrorActionPreference = 'Stop'
$process = Get-Process -Id {pid} -ErrorAction SilentlyContinue
if ($null -eq $process -or $process.ProcessName -ine 'wsl') {{ exit 1 }}
try {{
    $null = $process.Handle
    $info = Get-CimInstance Win32_Process -Filter 'ProcessId = {pid}'
    if ($info.CommandLine -notmatch '^(?:"[^"]+"|\S+) {expected}$' -or $process.HasExited) {{ exit 1 }}
    {action}
}} finally {{
    $process.Dispose()
}}
"""
    try:
        result = subprocess.run(
            ["powershell.exe", "-NoProfile", "-NonInteractive", "-Command", script],
            capture_output=True, timeout=5, creationflags=NO_WINDOW,
        )
    except (OSError, subprocess.TimeoutExpired):
        return False
    return result.returncode == 0


def wsl_run(bash_cmd: str, timeout: float = 45.0) -> tuple[int, str]:
    r = subprocess.run(
        ["wsl.exe", "-d", DISTRO, "-u", WSL_USER, "--", "bash", "-c", bash_cmd],
        capture_output=True, text=True, timeout=timeout, creationflags=NO_WINDOW,
    )
    return r.returncode, (r.stdout + "\n" + r.stderr).strip()


def sync_ext_local_config(tok: str) -> None:
    if not tok:
        return
    try:
        import json
        ext_cfg = APP_DIR.parent / "marketing-suite-local" / "extension" / "local-config.json"
        if ext_cfg.parent.is_dir():
            ext_cfg.write_text(
                json.dumps({"serverUrl": f"http://127.0.0.1:{PORT_SUITE}", "panelToken": tok}, indent=2),
                encoding="utf-8",
            )
    except Exception:
        pass


def cached_token() -> str:
    try:
        return TOKEN_CACHE.read_text(encoding="utf-8").strip()
    except (OSError, UnicodeError):
        return ""


def get_token(refresh: bool = False) -> str:
    token = "" if refresh else cached_token()
    if not token:
        try:
            rc, out = wsl_run("cat /home/ethan/marketing-suite/.token 2>/dev/null || true", timeout=15)
            if rc == 0 and out.strip():
                token = out.strip().splitlines()[-1].strip()
                TOKEN_CACHE.write_text(token, encoding="utf-8")
        except (OSError, UnicodeError, subprocess.SubprocessError):
            pass
    token = token or cached_token()
    sync_ext_local_config(token)
    return token


def panel_url(token: str) -> str:
    base = f"http://localhost:{PORT_SUITE}/"
    return f"{base}?token={token}" if token else base


def ensure_keepalive() -> None:
    if KEEPALIVE_PID.exists():
        try:
            old = int(KEEPALIVE_PID.read_text(encoding="utf-8").strip())
            if keepalive_running(old):
                return
        except Exception:
            pass
    p = subprocess.Popen(
        KEEPALIVE_COMMAND,
        stdin=subprocess.DEVNULL,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
        creationflags=NO_WINDOW | NEW_GROUP,
        close_fds=True,
    )
    KEEPALIVE_PID.write_text(str(p.pid), encoding="utf-8")


def ensure_tray() -> None:
    if not TRAY_PS1.exists():
        return
    subprocess.Popen(
        [
            "powershell.exe", "-NoProfile", "-WindowStyle", "Hidden",
            "-ExecutionPolicy", "Bypass", "-File", str(TRAY_PS1),
        ],
        stdin=subprocess.DEVNULL,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
        creationflags=NO_WINDOW | NEW_GROUP,
        close_fds=True,
    )


def open_app_window(url: str) -> int:
    for exe in CHROME_PATHS:
        if Path(exe).exists():
            try:
                subprocess.Popen(
                    [exe, f"--app={url}"],
                    stdin=subprocess.DEVNULL,
                    stdout=subprocess.DEVNULL,
                    stderr=subprocess.DEVNULL,
                    creationflags=NEW_GROUP,
                    close_fds=True,
                )
                return 0
            except OSError:
                pass
    try:
        if webbrowser.open(url):
            return 0
    except (OSError, webbrowser.Error):
        pass
    return show_error("Lỗi mở trình duyệt", "Không mở được trình duyệt để hiển thị Marketing Suite.")


def stop_all() -> int:
    try:
        code, output = wsl_run("bash ~/stop-local.sh", timeout=20)
    except (OSError, UnicodeError, subprocess.SubprocessError) as error:
        return show_error("Lỗi dừng dịch vụ", str(error))
    if code != 0:
        return show_error("Lỗi dừng dịch vụ", output[-800:] or f"Lệnh dừng trả mã lỗi {code}.")
    if KEEPALIVE_PID.exists():
        try:
            pid = int(KEEPALIVE_PID.read_text(encoding="utf-8").strip())
            keepalive_running(pid, stop=True)
        except Exception:
            pass
        try:
            KEEPALIVE_PID.unlink()
        except OSError:
            pass
    return 0


def start_backend(on_status) -> tuple[bool, str]:
    on_status("Đang khởi động WSL2 Ubuntu & giữ kết nối nền...", 20)
    ensure_keepalive()

    on_status("Đang khởi động Marketing Suite (3462) & AI Pool (18720)...", 45)
    rc, out = wsl_run("bash ~/start-local.sh", timeout=45)
    if rc != 0:
        return False, f"Không khởi động được Marketing Suite:\n\n{out[-800:]}"

    on_status("Đang đọc mã truy cập & kiểm tra máy chủ...", 75)
    url = panel_url(get_token(refresh=True))

    deadline = time.time() + 30.0
    while time.time() < deadline:
        if http_ok(url, timeout=1.5):
            on_status("Sẵn sàng! Đang mở Marketing Suite...", 100)
            ensure_tray()
            return True, url
        time.sleep(0.4)

    _, log_tail = wsl_run("tail -n 20 ~/marketing-suite/logs/marketing-suite.log 2>/dev/null || true", timeout=10)
    return False, f"Máy chủ không phản hồi trên cổng {PORT_SUITE} sau 30 giây.\n\nLog:\n{log_tail}"


def run_with_splash(no_open: bool = False) -> int:
    import tkinter as tk
    from tkinter import ttk

    root = tk.Tk()
    root.title("Marketing Suite")
    root.overrideredirect(True)
    root.configure(bg="#0f172a")
    root.attributes("-topmost", True)
    if ICON_PATH.exists():
        try:
            root.iconbitmap(str(ICON_PATH))
        except Exception:
            pass

    w, h = 420, 175
    sw, sh = root.winfo_screenwidth(), root.winfo_screenheight()
    root.geometry(f"{w}x{h}+{(sw - w)//2}+{(sh - h)//2}")

    outer = tk.Frame(root, bg="#10b981", padx=1, pady=1)
    outer.pack(fill="both", expand=True)
    card = tk.Frame(outer, bg="#0f172a", padx=24, pady=20)
    card.pack(fill="both", expand=True)

    tk.Label(
        card, text="Marketing Suite", font=("Segoe UI", 16, "bold"),
        fg="#f8fafc", bg="#0f172a", anchor="w",
    ).pack(fill="x")
    tk.Label(
        card, text="Panel tổng (3462)  •  AI Pool (18720)  •  WSL2 Ubuntu",
        font=("Segoe UI", 9), fg="#94a3b8", bg="#0f172a", anchor="w",
    ).pack(fill="x", pady=(2, 16))

    status_var = tk.StringVar(value="Đang chuẩn bị khởi động...")
    tk.Label(
        card, textvariable=status_var, font=("Segoe UI", 10),
        fg="#e2e8f0", bg="#0f172a", anchor="w",
    ).pack(fill="x", pady=(0, 8))

    style = ttk.Style(root)
    style.theme_use("clam")
    style.configure(
        "MS.Horizontal.TProgressbar",
        troughcolor="#1e293b", background="#10b981",
        bordercolor="#1e293b", lightcolor="#10b981", darkcolor="#10b981",
        thickness=8,
    )
    bar = ttk.Progressbar(card, style="MS.Horizontal.TProgressbar", mode="determinate", maximum=100)
    bar.pack(fill="x")

    result: dict = {"ok": False, "msg": ""}

    def on_status(text: str, pct: int) -> None:
        root.after(0, lambda: (status_var.set(text), bar.configure(value=pct)))

    def worker() -> None:
        try:
            ok, msg = start_backend(on_status)
            result["ok"] = ok
            result["msg"] = msg
        except Exception as e:
            result["ok"] = False
            result["msg"] = str(e)
        finally:
            root.after(250, root.destroy)

    threading.Thread(target=worker, daemon=True).start()
    root.mainloop()

    if result["ok"]:
        return 0 if no_open else open_app_window(result["msg"])
    return show_error("Lỗi khởi động", result["msg"])


def show_error(title: str, message: str) -> int:
    import tkinter as tk
    from tkinter import messagebox

    root = tk.Tk()
    root.withdraw()
    try:
        messagebox.showerror(f"Marketing Suite — {title}", message, parent=root)
    finally:
        root.destroy()
    return 1


def run_launcher(args: set[str]) -> int:
    if "--stop" in args:
        return stop_all()
    if "--restart" in args:
        stop_code = stop_all()
        if stop_code != 0:
            return stop_code
        time.sleep(0.8)

    no_open = "--no-open" in args

    # Fast path: da chay san -> mo thang, khong hien splash
    if port_listening(PORT_SUITE) and port_listening(PORT_POOL):
        for refresh in (False, True):
            url = panel_url(get_token(refresh=refresh))
            if http_ok(url, timeout=1.5):
                ensure_keepalive()
                ensure_tray()
                return 0 if no_open else open_app_window(url)

    return run_with_splash(no_open=no_open)


def main() -> int:
    args = set(sys.argv[1:])
    try:
        # Windows releases the lock when this process exits, even after a crash.
        with START_LOCK.open("a+b") as lock:
            lock.seek(0)
            try:
                msvcrt.locking(lock.fileno(), msvcrt.LK_NBLCK, 1)
            except OSError as error:
                if error.errno != errno.EACCES:
                    raise
                if args.intersection({"--stop", "--restart"}):
                    return show_error("Dịch vụ đang bận", "Marketing Suite đang xử lý yêu cầu trước. Hãy thử lại.")
                return 0
            return run_launcher(args)
    except OSError as error:
        return show_error("Lỗi khởi động", str(error))


if __name__ == "__main__":
    raise SystemExit(main())
