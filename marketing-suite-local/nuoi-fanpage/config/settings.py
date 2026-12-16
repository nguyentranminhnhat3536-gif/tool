"""Application configuration and path helpers."""

from __future__ import annotations

import os
from pathlib import Path

# Project root (parent of config/)
ROOT_DIR = Path(__file__).resolve().parent.parent

# Data directories (allow override via FB_DATA_DIR / FB_DB_PATH for Marketing Suite)
DATA_DIR = Path(os.getenv("FB_DATA_DIR", str(ROOT_DIR / "data")))
SESSIONS_DIR = DATA_DIR / "sessions"
UPLOADS_DIR = DATA_DIR / "uploads"
LOGS_DIR = DATA_DIR / "logs"
DB_PATH = Path(os.getenv("FB_DB_PATH", str(DATA_DIR / "fb_marketing.db")))

# Ensure directories exist
for _dir in (DATA_DIR, SESSIONS_DIR, UPLOADS_DIR, LOGS_DIR):
    _dir.mkdir(parents=True, exist_ok=True)

# Browser defaults
HEADLESS_DEFAULT = False  # Visible browser is more reliable for FB login/checkpoints
# chrome | msedge | chromium — chrome/msedge use installed browser if present
BROWSER_CHANNEL = os.getenv("FB_BROWSER_CHANNEL", "chromium")
SLOW_MO_MS = int(os.getenv("FB_SLOW_MO", "50"))  # slight slowdown for stability

# Human-like delay ranges (seconds)
DELAY_MIN = float(os.getenv("FB_DELAY_MIN", "1.5"))
DELAY_MAX = float(os.getenv("FB_DELAY_MAX", "4.0"))
TYPING_DELAY_MIN_MS = int(os.getenv("FB_TYPING_MIN", "40"))
TYPING_DELAY_MAX_MS = int(os.getenv("FB_TYPING_MAX", "120"))

# Retry policy
MAX_RETRIES = int(os.getenv("FB_MAX_RETRIES", "3"))
RETRY_BASE_DELAY = float(os.getenv("FB_RETRY_BASE", "8.0"))

# Scheduler & Parallel Workers (per-account concurrency)
SCHEDULER_POLL_SECONDS = int(os.getenv("FB_SCHEDULER_POLL", "30"))
SCHEDULER_MAX_WORKERS = int(os.getenv("FB_SCHEDULER_MAX_WORKERS", "6"))
SCHEDULER_POST_GAP_SECONDS = float(os.getenv("FB_SCHEDULER_POST_GAP", "8.0"))

# Facebook URLs
FB_HOME = "https://www.facebook.com/"
FB_LOGIN = "https://www.facebook.com/login"
FB_PAGES = "https://www.facebook.com/pages/?category=your_pages"

# ── Publishing policy (compliance-first) ──────────────────────
# graph = only official Meta Graph API (recommended)
# auto  = Graph first, browser only if BROWSER_AUTOMATION_ENABLED
# browser = browser only (discouraged)
PUBLISH_MODE = os.getenv("FB_PUBLISH_MODE", "graph").strip().lower()
GRAPH_API_VERSION = os.getenv("FB_GRAPH_VERSION", "v21.0")
# Browser automation is OFF by default to minimize policy risk
BROWSER_AUTOMATION_ENABLED = os.getenv("FB_BROWSER_ENABLED", "0").strip() in (
    "1",
    "true",
    "True",
    "yes",
)
# User must acknowledge POLICY.md risks before browser path works
POLICY_BROWSER_ACK = os.getenv("FB_POLICY_BROWSER_ACK", "0").strip() in (
    "1",
    "true",
    "True",
    "yes",
)

# App meta
APP_TITLE = "Nuôi Kênh Facebook Pro"
APP_VERSION = "4.0.0"
APP_TAGLINE = "Perfect Edition · Graph API · Nurture · Caption Studio"
