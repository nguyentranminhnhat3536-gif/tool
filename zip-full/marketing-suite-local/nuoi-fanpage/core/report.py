"""Weekly HTML health / activity report export."""

from __future__ import annotations

from datetime import datetime
from html import escape
from pathlib import Path
from typing import Any

from config import settings
from core.health import HealthEngine
from models.database import get_db


def export_weekly_html(channel_id: int | None = None) -> Path:
    db = get_db()
    health = HealthEngine()
    now = datetime.now()
    reports_dir = settings.DATA_DIR / "reports"
    reports_dir.mkdir(parents=True, exist_ok=True)

    channels = [db.get_channel(channel_id)] if channel_id else db.list_channels()
    channels = [c for c in channels if c]

    counts = db.count_posts_by_status()
    recent = db.list_posts(limit=30)
    logs = db.list_logs(limit=40)

    sections: list[str] = []
    for ch in channels:
        try:
            rep = health.evaluate(ch["id"], persist=True)
        except Exception as exc:  # noqa: BLE001
            rep = {"score": "?", "grade": "?", "recommendations": [str(exc)], "details": {}}
        recs = "".join(f"<li>{escape(str(r))}</li>" for r in rep.get("recommendations") or [])
        sections.append(
            f"""
            <section class="card">
              <h2>{escape(ch.get('name') or '')}</h2>
              <p>Mode: <b>{escape(str(ch.get('mode')))}</b> ·
                 Score: <b>{escape(str(rep.get('score')))}</b> ·
                 Grade: <b>{escape(str(rep.get('grade')))}</b></p>
              <h3>Gợi ý</h3>
              <ul>{recs or '<li>Không có</li>'}</ul>
            </section>
            """
        )

    post_rows = "".join(
        f"<tr><td>{p.get('id')}</td><td>{escape(str(p.get('status')))}</td>"
        f"<td>{escape((p.get('caption') or '')[:80])}</td>"
        f"<td>{escape(str(p.get('scheduled_at') or p.get('published_at') or ''))}</td></tr>"
        for p in recent
    )
    log_rows = "".join(
        f"<tr><td>{escape(str(l.get('created_at')))}</td>"
        f"<td>{escape(str(l.get('level')))}</td>"
        f"<td>{escape(str(l.get('message')))}</td></tr>"
        for l in logs
    )

    html = f"""<!DOCTYPE html>
<html lang="vi"><head><meta charset="utf-8"/>
<title>Báo cáo nuôi kênh — {now.strftime('%Y-%m-%d')}</title>
<style>
body{{font-family:Inter,Segoe UI,sans-serif;background:#f5f7fb;color:#101828;margin:0;padding:24px}}
h1{{margin:0 0 8px}} .muted{{color:#667085}}
.card{{background:#fff;border-radius:14px;padding:16px 18px;margin:14px 0;
box-shadow:0 2px 10px rgba(16,24,40,.06);border:1px solid #e8eef5}}
table{{width:100%;border-collapse:collapse;font-size:14px}}
th,td{{border-bottom:1px solid #eef2f6;padding:8px;text-align:left;vertical-align:top}}
th{{color:#667085;font-weight:600}}
.badge{{display:inline-block;background:#ecfdf3;color:#027a48;padding:2px 8px;border-radius:999px;font-size:12px}}
</style></head><body>
<h1>🌱 Báo cáo Nuôi Kênh Facebook Pro</h1>
<p class="muted">Xuất lúc {now.strftime('%Y-%m-%d %H:%M:%S')} · v{settings.APP_VERSION}
 · <span class="badge">local report</span></p>
<section class="card">
<h2>Tổng quan hệ thống</h2>
<p>Posts by status: {escape(json_dumps(counts))}</p>
</section>
{''.join(sections) if sections else '<section class="card"><p>Chưa có kênh nuôi.</p></section>'}
<section class="card">
<h2>Bài gần đây</h2>
<table><thead><tr><th>ID</th><th>Status</th><th>Caption</th><th>Time</th></tr></thead>
<tbody>{post_rows or '<tr><td colspan=4>Trống</td></tr>'}</tbody></table>
</section>
<section class="card">
<h2>Nhật ký</h2>
<table><thead><tr><th>Time</th><th>Level</th><th>Message</th></tr></thead>
<tbody>{log_rows or '<tr><td colspan=3>Trống</td></tr>'}</tbody></table>
</section>
<p class="muted">File này chỉ lưu trên máy bạn — không gửi token/secret.</p>
</body></html>
"""
    out = reports_dir / f"report_{now.strftime('%Y%m%d_%H%M%S')}.html"
    out.write_text(html, encoding="utf-8")
    return out


def json_dumps(obj: Any) -> str:
    import json

    return json.dumps(obj, ensure_ascii=False)
