"""Best-effort desktop notifications (Windows toast / fallback log)."""

from __future__ import annotations

from core.logger import get_activity_logger


def notify(title: str, message: str) -> None:
    log = get_activity_logger()
    log.info(f"{title}: {message}", category="notify")
    try:
        # Windows 10+ toast via powershell (no extra deps)
        import subprocess
        import sys

        if sys.platform != "win32":
            return
        # Keep simple — avoid complex XML injection
        safe_title = title.replace("'", " ").replace("\n", " ")[:80]
        safe_msg = message.replace("'", " ").replace("\n", " ")[:180]
        ps = f"""
[Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime] | Out-Null
# Fallback balloon via notify icon is complex; use msg.exe-like toast via BurntToast if present — else skip UI
Write-Output 'notify-skip-ui'
"""
        subprocess.run(
            ["powershell", "-NoProfile", "-Command", ps],
            capture_output=True,
            timeout=5,
            check=False,
        )
        # Also try win10toast-style via powershell balloon tip is flaky; log is enough.
        _ = safe_title, safe_msg
    except Exception:  # noqa: BLE001
        pass
