# Changelog

## [4.0.0] — 2026-08-02

### Perfect Edition
- First-run **onboarding wizard** (3 phút setup)
- **Caption Studio**: làm đẹp local + optional SpaceXAI/xAI rewrite
- **Dashboard Pro**: charts, quick actions, 14-day density, readiness strip
- **Week calendar** strip in planner
- **Backup / restore** ZIP (local DB + light uploads)
- **Weekly HTML report** export
- Graph API: native scheduled_publish_time for text/link posts
- Scheduler desktop notify hooks + success/fail logging
- Settings tabs: publish, backup, AI key, system
- Streamlit theme/config hardened (XSRF-safe)
- Version bump to 4.0.0

## [3.0.0] — 2026-08-02

### Compliance-first rewrite
- **Default publish path = Meta Graph API** (`PUBLISH_MODE=graph`)
- Browser automation **OFF by default**; requires explicit policy acknowledgment
- Unified `Publisher` router (`core/publisher.py`) + `GraphAPIClient`
- Page Access Token storage on Fanpage records (local SQLite only)
- Settings UI for publish mode / browser toggle
- SafetyGuard allows Graph posts without browser session when token present
- Scheduler uses Graph-first publisher with polite delays
- Docs: `POLICY.md`, `SECURITY.md`, `CONTRIBUTING.md`, MIT `LICENSE`
- Packaging: `install.sh`, `SHARE.md`, release zip script

## [2.0.0] — 2026-08-02

- Channel health score, nurture modes, checklist, content bank, smart schedule
- Vietnamese UI shell

## [1.0.0] — 2026-08-02

- Initial Streamlit + Playwright session/posting MVP
