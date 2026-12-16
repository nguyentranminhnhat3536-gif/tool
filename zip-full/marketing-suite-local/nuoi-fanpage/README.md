# Nuoi Kenh Facebook Pro

[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Python 3.10+](https://img.shields.io/badge/python-3.10%2B-blue.svg)](https://www.python.org/downloads/)
[![Publish](https://img.shields.io/badge/publish-Graph%20API%20first-success.svg)](POLICY.md)
[![Version](https://img.shields.io/badge/version-4.0.0%20Perfect-purple.svg)](CHANGELOG.md)

**Local-first · Compliance-first · Meta Graph API · Perfect Edition v4**

> **Repo:** https://github.com/hieutdbc/nuoi-kenh-facebook-pro  
> **Releases / ZIP:** https://github.com/hieutdbc/nuoi-kenh-facebook-pro/releases

Local studio to nurture Facebook **Pages** you own: onboarding, health score, checklist, **Caption Studio**, content bank, safe scheduler, backup/report, and **official Graph API** posting.

Browser automation is **OFF by default**. See `POLICY.md`.

---

## Why this is safer

| Principle | Implementation |
|-----------|----------------|
| Official channel first | `PUBLISH_MODE=graph` + Page Access Token |
| No silent bots | Browser path requires Settings toggle + POLICY ack |
| Human-like volume | SafetyGuard: max posts/day, min hours gap, fail cooldown |
| No engagement spam tools | No auto-like / auto-follow / mass join |
| Secrets stay local | Tokens & sessions gitignored under `data/` |

---

## Features (v4 Perfect)

- **Onboarding wizard** (3-minute setup)
- **Graph API publish** (text, link, photos; schedule text via API)
- **Caption Studio** — offline polish + optional xAI / SpaceXAI rewrite
- **Channel health score** (0–100) + recommendations
- **Nurture modes**: Warm-up · Grow · Maintain · Recover
- **Daily checklist** + content bank + smart schedule
- **Dashboard Pro** — charts, quick actions, 14-day density
- **Week calendar** + queue planner
- **Backup / restore** + HTML weekly report
- Vietnamese UI + Playbook + POLICY / SECURITY / MIT

---

## Quick start

### Clone from GitHub

```bash
git clone https://github.com/hieutdbc/nuoi-kenh-facebook-pro.git
cd nuoi-kenh-facebook-pro
```

### Windows

```bat
install.bat
run.bat
```

### macOS / Linux

```bash
chmod +x install.sh run.sh
./install.sh
./run.sh
```

Open **http://localhost:8501**

### Requirements

- Python **3.10+**
- Internet (Graph API)
- A Facebook **Page** you manage + Meta Developer Page Access Token

Playwright/Chromium is **optional** (only if you enable browser mode later).

---

## First-time setup (recommended)

1. Complete the **onboarding wizard** (or skip and configure manually).
2. In [Meta for Developers](https://developers.facebook.com/) create an app and a **Page Access Token** with minimum scopes such as:
   - `pages_show_list`
   - `pages_read_engagement`
   - `pages_manage_posts`
3. Add Fanpage: name + Graph Page ID + token.
4. Create a nurture channel (Warm-up if new).
5. Use **Caption Studio** / content bank → smart schedule.
6. Keep **Scheduler** on while the PC runs for due posts.
7. Daily checklist (reply comments for real).
8. Weekly: enter Insights → health score → export HTML report.

More: [`docs/GETTING_STARTED_VI.md`](docs/GETTING_STARTED_VI.md) · [`POLICY.md`](POLICY.md) · [`SHARE.md`](SHARE.md)

---

## Project layout

```text
├── app.py                 # Streamlit entry (v4)
├── config/settings.py     # Safe defaults
├── core/
│   ├── graph_api.py       # Meta Graph client
│   ├── publisher.py       # Graph-first router
│   ├── caption_studio.py  # Local + optional AI captions
│   ├── backup.py / report.py
│   ├── safety.py / nurture.py / health.py / scheduler.py
│   └── facebook.py        # Optional Playwright (discouraged)
├── ui/                    # Streamlit pages
├── models/                # SQLite
├── POLICY.md · SECURITY.md · LICENSE
└── install.bat / run.bat / install.sh / run.sh
```

---

## Configuration

| Variable | Default | Meaning |
|----------|---------|---------|
| `FB_PUBLISH_MODE` | `graph` | `graph` \| `auto` \| `browser` |
| `FB_BROWSER_ENABLED` | `0` | Enable Playwright path |
| `FB_POLICY_BROWSER_ACK` | `0` | User acknowledged POLICY |
| `FB_GRAPH_VERSION` | `v21.0` | Graph API version |
| `XAI_API_KEY` | empty | Optional Caption Studio AI (xAI) |

---

## What this is NOT

- Not a spam / growth-hacking bot
- Not a checkpoint bypass tool
- Not affiliated with Meta

You are responsible for content and compliance.

---

## Contributing & license

See [`CONTRIBUTING.md`](CONTRIBUTING.md).  
Licensed under **MIT** — [`LICENSE`](LICENSE).

## Changelog

See [`CHANGELOG.md`](CHANGELOG.md).
