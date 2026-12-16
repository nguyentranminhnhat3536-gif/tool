# Security Policy

## Supported versions

| Version | Supported |
|---------|-----------|
| 3.x     | ✅ |
| < 3.0   | Best-effort |

## Sensitive data on disk

| Path | Sensitivity |
|------|-------------|
| `data/fb_marketing.db` | High — may contain Page Access Tokens |
| `data/sessions/` | Critical — browser login profiles |
| `data/uploads/` | Medium — your media files |
| `.env` | High — if you store secrets there |

These paths are **gitignored**. Never force-add them to a public repo.

## Reporting a vulnerability

If you find a security issue in this project (e.g. token leakage in logs, path traversal):

1. **Do not** open a public GitHub issue with exploit details.  
2. Contact the maintainer privately (GitHub Security Advisory if the repo enables it).  
3. Include steps to reproduce and impact assessment.

## Hardening checklist for users

- [ ] Run only on a personal/trusted computer  
- [ ] Do not expose Streamlit port (`8501`) to the public internet without auth  
- [ ] Use long-lived Page tokens with **minimum scopes**  
- [ ] Rotate tokens if the machine is shared or compromised  
- [ ] Keep OS and Python dependencies updated  
- [ ] Leave **browser automation OFF** unless necessary  

## What we will not do

This project will not add features whose primary purpose is:

- Credential stuffing / account takeover  
- Mass engagement fraud  
- Bypassing Meta security checkpoints as a product goal  
