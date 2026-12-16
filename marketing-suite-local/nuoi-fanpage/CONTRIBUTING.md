# Contributing

Thanks for helping improve **Nuôi Kênh Facebook Pro**.

## Principles

1. **Compliance-first** — prefer Meta Graph API over UI automation.  
2. **Local-first** — no mandatory cloud backend.  
3. **Safety defaults** — new risky features must be opt-in and documented in `POLICY.md`.  
4. **Clear Vietnamese + English** docs when user-facing.

## Dev setup

```bash
python -m venv .venv
# Windows
.venv\Scripts\activate
# macOS/Linux
source .venv/bin/activate

pip install -r requirements.txt
playwright install chromium   # only if testing browser path
streamlit run app.py
```

## Pull requests

- Keep PRs focused (one feature / fix).  
- Do not commit `data/`, tokens, sessions, or personal DB files.  
- Update `CHANGELOG.md` for user-visible changes.  
- If you touch browser automation, explain residual policy risk.

## Code style

- Python 3.10+  
- Prefer stdlib where reasonable  
- Avoid secret logging  

## Feature ideas we welcome

- Better Graph API media (Resumable video upload)  
- Insights import helpers (manual CSV)  
- Export weekly health report  
- i18n polish  

## Feature ideas we will reject

- Mass auto-like / auto-follow  
- Captcha / checkpoint bypass services  
- Undisclosed “undetectable bot” claims  
