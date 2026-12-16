"""SQLite persistence for accounts, posts, pages, and activity logs."""

from __future__ import annotations

import json
import sqlite3
import threading
from contextlib import contextmanager
from datetime import datetime
from pathlib import Path
from typing import Any, Generator, Optional

from config import settings


def _now() -> str:
    return datetime.now().strftime("%Y-%m-%d %H:%M:%S")


class Database:
    """Thread-safe thin wrapper around SQLite."""

    def __init__(self, db_path: Path | str | None = None) -> None:
        self.db_path = Path(db_path or settings.DB_PATH)
        self.db_path.parent.mkdir(parents=True, exist_ok=True)
        self._lock = threading.RLock()
        self._init_schema()

    @contextmanager
    def connect(self) -> Generator[sqlite3.Connection, None, None]:
        with self._lock:
            conn = sqlite3.connect(str(self.db_path), timeout=15.0, check_same_thread=False)
            conn.row_factory = sqlite3.Row
            conn.execute("PRAGMA foreign_keys = ON")
            conn.execute("PRAGMA busy_timeout = 10000")
            try:
                yield conn
                conn.commit()
            except Exception:
                conn.rollback()
                raise
            finally:
                conn.close()

    def _init_schema(self) -> None:
        with self.connect() as conn:
            conn.execute("PRAGMA journal_mode = WAL")
            conn.executescript(
                """
                CREATE TABLE IF NOT EXISTS accounts (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    name TEXT NOT NULL UNIQUE,
                    profile_dir TEXT NOT NULL,
                    notes TEXT DEFAULT '',
                    status TEXT DEFAULT 'inactive',
                    last_login TEXT,
                    created_at TEXT NOT NULL,
                    updated_at TEXT NOT NULL
                );

                CREATE TABLE IF NOT EXISTS pages (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    account_id INTEGER NOT NULL,
                    page_name TEXT NOT NULL,
                    page_url TEXT,
                    page_id TEXT,
                    is_default INTEGER DEFAULT 0,
                    created_at TEXT NOT NULL,
                    FOREIGN KEY (account_id) REFERENCES accounts(id) ON DELETE CASCADE,
                    UNIQUE(account_id, page_name)
                );

                CREATE TABLE IF NOT EXISTS posts (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    account_id INTEGER NOT NULL,
                    page_id INTEGER,
                    caption TEXT DEFAULT '',
                    media_paths TEXT DEFAULT '[]',
                    link_url TEXT DEFAULT '',
                    target_type TEXT DEFAULT 'page',
                    status TEXT DEFAULT 'draft',
                    scheduled_at TEXT,
                    published_at TEXT,
                    error_message TEXT DEFAULT '',
                    retry_count INTEGER DEFAULT 0,
                    created_at TEXT NOT NULL,
                    updated_at TEXT NOT NULL,
                    FOREIGN KEY (account_id) REFERENCES accounts(id) ON DELETE CASCADE,
                    FOREIGN KEY (page_id) REFERENCES pages(id) ON DELETE SET NULL
                );

                CREATE TABLE IF NOT EXISTS activity_logs (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    level TEXT DEFAULT 'INFO',
                    category TEXT DEFAULT 'system',
                    message TEXT NOT NULL,
                    details TEXT DEFAULT '',
                    account_id INTEGER,
                    post_id INTEGER,
                    created_at TEXT NOT NULL
                );

                CREATE TABLE IF NOT EXISTS profile_drafts (
                    id INTEGER PRIMARY KEY,
                    owner TEXT NOT NULL,
                    profile_url TEXT NOT NULL,
                    caption TEXT NOT NULL,
                    scheduled_at TEXT NOT NULL,
                    status TEXT NOT NULL DEFAULT 'draft' CHECK (status IN ('draft', 'approved', 'published')),
                    revision INTEGER NOT NULL DEFAULT 1,
                    permalink TEXT UNIQUE,
                    confirmed_at TEXT
                );

                CREATE TABLE IF NOT EXISTS invite_tasks (
                    id INTEGER PRIMARY KEY,
                    owner TEXT NOT NULL,
                    owner_key TEXT NOT NULL,
                    kind TEXT NOT NULL CHECK (kind IN ('page', 'group', 'friend')),
                    destination_url TEXT NOT NULL,
                    status TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'in_progress', 'done', 'unavailable')),
                    UNIQUE (owner_key, kind, destination_url)
                );

                CREATE INDEX IF NOT EXISTS idx_posts_status ON posts(status);
                CREATE INDEX IF NOT EXISTS idx_posts_scheduled ON posts(scheduled_at);
                CREATE INDEX IF NOT EXISTS idx_logs_created ON activity_logs(created_at);
                """
            )
            # Nurture / channel-health tables
            from models.nurture_schema import NURTURE_SCHEMA

            conn.executescript(NURTURE_SCHEMA)
            self._migrate_posts_columns(conn)

    def _migrate_posts_columns(self, conn: sqlite3.Connection) -> None:
        """Add optional nurture columns to posts if missing."""
        cols = {
            r[1] for r in conn.execute("PRAGMA table_info(posts)").fetchall()
        }
        extras = {
            "channel_id": "INTEGER",
            "pillar": "TEXT DEFAULT ''",
            "content_type": "TEXT DEFAULT 'post'",
            "priority": "INTEGER DEFAULT 2",
        }
        for name, decl in extras.items():
            if name not in cols:
                conn.execute(f"ALTER TABLE posts ADD COLUMN {name} {decl}")
        self._migrate_pages_columns(conn)
        self._migrate_app_settings(conn)

    def _migrate_pages_columns(self, conn: sqlite3.Connection) -> None:
        cols = {r[1] for r in conn.execute("PRAGMA table_info(pages)").fetchall()}
        extras = {
            "graph_page_id": "TEXT DEFAULT ''",
            "access_token": "TEXT DEFAULT ''",
            "token_note": "TEXT DEFAULT ''",
        }
        for name, decl in extras.items():
            if name not in cols:
                conn.execute(f"ALTER TABLE pages ADD COLUMN {name} {decl}")

    def _migrate_app_settings(self, conn: sqlite3.Connection) -> None:
        conn.execute(
            """
            CREATE TABLE IF NOT EXISTS app_settings (
                key TEXT PRIMARY KEY,
                value TEXT DEFAULT '',
                updated_at TEXT NOT NULL
            )
            """
        )

    # ── Accounts ──────────────────────────────────────────────

    def create_account(self, name: str, profile_dir: str, notes: str = "") -> int:
        now = _now()
        with self.connect() as conn:
            cur = conn.execute(
                """
                INSERT INTO accounts (name, profile_dir, notes, status, created_at, updated_at)
                VALUES (?, ?, ?, 'inactive', ?, ?)
                """,
                (name, profile_dir, notes, now, now),
            )
            return int(cur.lastrowid)

    def list_accounts(self) -> list[dict[str, Any]]:
        with self.connect() as conn:
            rows = conn.execute(
                "SELECT * FROM accounts ORDER BY created_at DESC"
            ).fetchall()
            return [dict(r) for r in rows]

    def get_account(self, account_id: int) -> Optional[dict[str, Any]]:
        with self.connect() as conn:
            row = conn.execute(
                "SELECT * FROM accounts WHERE id = ?", (account_id,)
            ).fetchone()
            return dict(row) if row else None

    def update_account_status(
        self, account_id: int, status: str, last_login: str | None = None
    ) -> None:
        now = _now()
        with self.connect() as conn:
            if last_login:
                conn.execute(
                    """
                    UPDATE accounts
                    SET status = ?, last_login = ?, updated_at = ?
                    WHERE id = ?
                    """,
                    (status, last_login, now, account_id),
                )
            else:
                conn.execute(
                    "UPDATE accounts SET status = ?, updated_at = ? WHERE id = ?",
                    (status, now, account_id),
                )

    def delete_account(self, account_id: int) -> None:
        with self.connect() as conn:
            conn.execute("DELETE FROM accounts WHERE id = ?", (account_id,))

    # ── Pages ─────────────────────────────────────────────────

    def upsert_page(
        self,
        account_id: int,
        page_name: str,
        page_url: str = "",
        page_id: str = "",
        is_default: bool = False,
        graph_page_id: str = "",
        access_token: str = "",
        token_note: str = "",
    ) -> int:
        now = _now()
        with self.connect() as conn:
            existing = conn.execute(
                "SELECT id FROM pages WHERE account_id = ? AND page_name = ?",
                (account_id, page_name),
            ).fetchone()
            if existing:
                # Only overwrite token fields when provided (keep old secrets)
                row = conn.execute(
                    "SELECT * FROM pages WHERE id = ?", (existing["id"],)
                ).fetchone()
                gpid = graph_page_id or (row["graph_page_id"] if "graph_page_id" in row.keys() else "") or page_id
                token = access_token if access_token else (
                    row["access_token"] if "access_token" in row.keys() else ""
                )
                note = token_note if token_note else (
                    row["token_note"] if "token_note" in row.keys() else ""
                )
                conn.execute(
                    """
                    UPDATE pages
                    SET page_url = ?, page_id = ?, is_default = ?,
                        graph_page_id = ?, access_token = ?, token_note = ?
                    WHERE id = ?
                    """,
                    (
                        page_url,
                        page_id or gpid,
                        int(is_default),
                        gpid,
                        token,
                        note,
                        existing["id"],
                    ),
                )
                return int(existing["id"])
            cur = conn.execute(
                """
                INSERT INTO pages (
                    account_id, page_name, page_url, page_id, is_default, created_at,
                    graph_page_id, access_token, token_note
                )
                VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
                """,
                (
                    account_id,
                    page_name,
                    page_url,
                    page_id or graph_page_id,
                    int(is_default),
                    now,
                    graph_page_id or page_id,
                    access_token,
                    token_note,
                ),
            )
            return int(cur.lastrowid)

    def update_page_graph_credentials(
        self,
        page_row_id: int,
        graph_page_id: str,
        access_token: str,
        token_note: str = "",
    ) -> None:
        with self.connect() as conn:
            conn.execute(
                """
                UPDATE pages
                SET graph_page_id = ?, access_token = ?, token_note = ?,
                    page_id = CASE WHEN page_id IS NULL OR page_id = '' THEN ? ELSE page_id END
                WHERE id = ?
                """,
                (graph_page_id, access_token, token_note, graph_page_id, page_row_id),
            )

    def get_setting(self, key: str, default: str = "") -> str:
        with self.connect() as conn:
            row = conn.execute(
                "SELECT value FROM app_settings WHERE key = ?", (key,)
            ).fetchone()
            return row["value"] if row else default

    def set_setting(self, key: str, value: str) -> None:
        with self.connect() as conn:
            conn.execute(
                """
                INSERT INTO app_settings (key, value, updated_at)
                VALUES (?, ?, ?)
                ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at
                """,
                (key, value, _now()),
            )

    def list_pages(self, account_id: int | None = None) -> list[dict[str, Any]]:
        with self.connect() as conn:
            if account_id is not None:
                rows = conn.execute(
                    "SELECT * FROM pages WHERE account_id = ? ORDER BY page_name",
                    (account_id,),
                ).fetchall()
            else:
                rows = conn.execute(
                    "SELECT p.*, a.name AS account_name FROM pages p "
                    "JOIN accounts a ON a.id = p.account_id ORDER BY p.page_name"
                ).fetchall()
            return [dict(r) for r in rows]

    def delete_page(self, page_id: int) -> None:
        with self.connect() as conn:
            conn.execute("DELETE FROM pages WHERE id = ?", (page_id,))

    # ── Posts ─────────────────────────────────────────────────

    def create_post(
        self,
        account_id: int,
        caption: str = "",
        media_paths: list[str] | None = None,
        link_url: str = "",
        page_id: int | None = None,
        target_type: str = "page",
        status: str = "draft",
        scheduled_at: str | None = None,
        channel_id: int | None = None,
        pillar: str = "",
        content_type: str = "post",
        priority: int = 2,
    ) -> int:
        now = _now()
        media_json = json.dumps(media_paths or [], ensure_ascii=False)
        with self.connect() as conn:
            cur = conn.execute(
                """
                INSERT INTO posts (
                    account_id, page_id, caption, media_paths, link_url,
                    target_type, status, scheduled_at, created_at, updated_at,
                    channel_id, pillar, content_type, priority
                ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
                """,
                (
                    account_id,
                    page_id,
                    caption,
                    media_json,
                    link_url,
                    target_type,
                    status,
                    scheduled_at,
                    now,
                    now,
                    channel_id,
                    pillar,
                    content_type,
                    priority,
                ),
            )
            return int(cur.lastrowid)

    def update_post(self, post_id: int, **fields: Any) -> None:
        if not fields:
            return
        allowed = {
            "caption",
            "media_paths",
            "link_url",
            "page_id",
            "target_type",
            "status",
            "scheduled_at",
            "published_at",
            "error_message",
            "retry_count",
            "channel_id",
            "pillar",
            "content_type",
            "priority",
        }
        updates = []
        values: list[Any] = []
        for key, value in fields.items():
            if key not in allowed:
                continue
            if key == "media_paths" and isinstance(value, list):
                value = json.dumps(value, ensure_ascii=False)
            updates.append(f"{key} = ?")
            values.append(value)
        if not updates:
            return
        updates.append("updated_at = ?")
        values.append(_now())
        values.append(post_id)
        with self.connect() as conn:
            conn.execute(
                f"UPDATE posts SET {', '.join(updates)} WHERE id = ?",
                values,
            )

    def get_post(self, post_id: int) -> Optional[dict[str, Any]]:
        with self.connect() as conn:
            row = conn.execute("SELECT * FROM posts WHERE id = ?", (post_id,)).fetchone()
            if not row:
                return None
            data = dict(row)
            data["media_paths"] = json.loads(data.get("media_paths") or "[]")
            return data

    def list_posts(
        self,
        status: str | None = None,
        account_id: int | None = None,
        limit: int = 200,
    ) -> list[dict[str, Any]]:
        clauses: list[str] = []
        params: list[Any] = []
        if status:
            clauses.append("p.status = ?")
            params.append(status)
        if account_id is not None:
            clauses.append("p.account_id = ?")
            params.append(account_id)
        where = f"WHERE {' AND '.join(clauses)}" if clauses else ""
        params.append(limit)
        sql = f"""
            SELECT p.*, a.name AS account_name, pg.page_name
            FROM posts p
            JOIN accounts a ON a.id = p.account_id
            LEFT JOIN pages pg ON pg.id = p.page_id
            {where}
            ORDER BY
                CASE p.status
                    WHEN 'scheduled' THEN 0
                    WHEN 'pending' THEN 1
                    WHEN 'publishing' THEN 2
                    WHEN 'failed' THEN 3
                    WHEN 'draft' THEN 4
                    ELSE 5
                END,
                COALESCE(p.scheduled_at, p.created_at) DESC
            LIMIT ?
        """
        with self.connect() as conn:
            rows = conn.execute(sql, params).fetchall()
            result = []
            for r in rows:
                d = dict(r)
                d["media_paths"] = json.loads(d.get("media_paths") or "[]")
                result.append(d)
            return result

    def get_due_scheduled_posts(self) -> list[dict[str, Any]]:
        now = _now()
        with self.connect() as conn:
            rows = conn.execute(
                """
                SELECT * FROM posts
                WHERE status = 'scheduled'
                  AND scheduled_at IS NOT NULL
                  AND scheduled_at <= ?
                ORDER BY scheduled_at ASC
                """,
                (now,),
            ).fetchall()
            result = []
            for r in rows:
                d = dict(r)
                d["media_paths"] = json.loads(d.get("media_paths") or "[]")
                result.append(d)
            return result

    def delete_post(self, post_id: int) -> None:
        with self.connect() as conn:
            conn.execute("DELETE FROM posts WHERE id = ?", (post_id,))

    def count_posts_by_status(self) -> dict[str, int]:
        with self.connect() as conn:
            rows = conn.execute(
                "SELECT status, COUNT(*) AS cnt FROM posts GROUP BY status"
            ).fetchall()
            return {r["status"]: r["cnt"] for r in rows}

    # ── Activity logs ─────────────────────────────────────────

    def add_log(
        self,
        message: str,
        level: str = "INFO",
        category: str = "system",
        details: str = "",
        account_id: int | None = None,
        post_id: int | None = None,
    ) -> int:
        with self.connect() as conn:
            cur = conn.execute(
                """
                INSERT INTO activity_logs
                    (level, category, message, details, account_id, post_id, created_at)
                VALUES (?, ?, ?, ?, ?, ?, ?)
                """,
                (level, category, message, details, account_id, post_id, _now()),
            )
            return int(cur.lastrowid)

    def list_logs(
        self,
        limit: int = 100,
        level: str | None = None,
        category: str | None = None,
    ) -> list[dict[str, Any]]:
        clauses: list[str] = []
        params: list[Any] = []
        if level:
            clauses.append("level = ?")
            params.append(level)
        if category:
            clauses.append("category = ?")
            params.append(category)
        where = f"WHERE {' AND '.join(clauses)}" if clauses else ""
        params.append(limit)
        with self.connect() as conn:
            rows = conn.execute(
                f"""
                SELECT * FROM activity_logs
                {where}
                ORDER BY id DESC
                LIMIT ?
                """,
                params,
            ).fetchall()
            return [dict(r) for r in rows]

    def clear_logs(self, older_than_days: int | None = None) -> int:
        with self.connect() as conn:
            if older_than_days is None:
                cur = conn.execute("DELETE FROM activity_logs")
            else:
                cur = conn.execute(
                    """
                    DELETE FROM activity_logs
                    WHERE created_at < datetime('now', ?)
                    """,
                    (f"-{older_than_days} days",),
                )
            return cur.rowcount

    # ── Channels (nurture profiles) ───────────────────────────

    def create_channel(
        self,
        account_id: int,
        name: str,
        page_id: int | None = None,
        niche: str = "",
        audience: str = "",
        mode: str = "grow",
        goals: str = "",
        content_pillars: list[str] | None = None,
        preferred_times: list[str] | None = None,
        max_posts_per_day: int = 2,
        min_hours_between_posts: float = 4.0,
        posts_per_week_target: int = 7,
        notes: str = "",
    ) -> int:
        now = _now()
        pillars = content_pillars or [
            "value",
            "story",
            "engagement",
            "edu",
            "promo",
            "bts",
        ]
        times = preferred_times or ["09:00", "12:30", "19:30"]
        with self.connect() as conn:
            cur = conn.execute(
                """
                INSERT INTO channels (
                    account_id, page_id, name, niche, audience, mode, status,
                    goals, content_pillars, preferred_times, max_posts_per_day,
                    min_hours_between_posts, posts_per_week_target, warmup_day,
                    notes, created_at, updated_at
                ) VALUES (?, ?, ?, ?, ?, ?, 'active', ?, ?, ?, ?, ?, ?, 0, ?, ?, ?)
                """,
                (
                    account_id,
                    page_id,
                    name,
                    niche,
                    audience,
                    mode,
                    goals,
                    json.dumps(pillars, ensure_ascii=False),
                    json.dumps(times, ensure_ascii=False),
                    max_posts_per_day,
                    min_hours_between_posts,
                    posts_per_week_target,
                    notes,
                    now,
                    now,
                ),
            )
            return int(cur.lastrowid)

    def update_channel(self, channel_id: int, **fields: Any) -> None:
        allowed = {
            "page_id",
            "name",
            "niche",
            "audience",
            "mode",
            "status",
            "goals",
            "content_pillars",
            "preferred_times",
            "max_posts_per_day",
            "min_hours_between_posts",
            "posts_per_week_target",
            "warmup_day",
            "notes",
        }
        updates: list[str] = []
        values: list[Any] = []
        for key, value in fields.items():
            if key not in allowed:
                continue
            if key in ("content_pillars", "preferred_times") and isinstance(value, list):
                value = json.dumps(value, ensure_ascii=False)
            updates.append(f"{key} = ?")
            values.append(value)
        if not updates:
            return
        updates.append("updated_at = ?")
        values.append(_now())
        values.append(channel_id)
        with self.connect() as conn:
            conn.execute(
                f"UPDATE channels SET {', '.join(updates)} WHERE id = ?",
                values,
            )

    def get_channel(self, channel_id: int) -> Optional[dict[str, Any]]:
        with self.connect() as conn:
            row = conn.execute(
                """
                SELECT c.*, a.name AS account_name, a.status AS account_status,
                       p.page_name, p.page_url
                FROM channels c
                JOIN accounts a ON a.id = c.account_id
                LEFT JOIN pages p ON p.id = c.page_id
                WHERE c.id = ?
                """,
                (channel_id,),
            ).fetchone()
            if not row:
                return None
            return self._parse_channel(dict(row))

    def list_channels(self, account_id: int | None = None) -> list[dict[str, Any]]:
        with self.connect() as conn:
            if account_id is not None:
                rows = conn.execute(
                    """
                    SELECT c.*, a.name AS account_name, a.status AS account_status,
                           p.page_name, p.page_url
                    FROM channels c
                    JOIN accounts a ON a.id = c.account_id
                    LEFT JOIN pages p ON p.id = c.page_id
                    WHERE c.account_id = ?
                    ORDER BY c.updated_at DESC
                    """,
                    (account_id,),
                ).fetchall()
            else:
                rows = conn.execute(
                    """
                    SELECT c.*, a.name AS account_name, a.status AS account_status,
                           p.page_name, p.page_url
                    FROM channels c
                    JOIN accounts a ON a.id = c.account_id
                    LEFT JOIN pages p ON p.id = c.page_id
                    ORDER BY c.updated_at DESC
                    """
                ).fetchall()
            return [self._parse_channel(dict(r)) for r in rows]

    def delete_channel(self, channel_id: int) -> None:
        with self.connect() as conn:
            conn.execute("DELETE FROM channels WHERE id = ?", (channel_id,))

    def _parse_channel(self, data: dict[str, Any]) -> dict[str, Any]:
        data["content_pillars"] = json.loads(data.get("content_pillars") or "[]")
        data["preferred_times"] = json.loads(data.get("preferred_times") or "[]")
        return data

    # ── Content bank ──────────────────────────────────────────

    def create_content_item(
        self,
        title: str,
        body: str = "",
        pillar: str = "value",
        content_type: str = "post",
        channel_id: int | None = None,
        media_hint: str = "",
        hashtags: str = "",
        cta: str = "",
        status: str = "ready",
    ) -> int:
        now = _now()
        with self.connect() as conn:
            cur = conn.execute(
                """
                INSERT INTO content_items (
                    channel_id, title, body, pillar, content_type, media_hint,
                    hashtags, cta, status, times_used, created_at, updated_at
                ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, 0, ?, ?)
                """,
                (
                    channel_id,
                    title,
                    body,
                    pillar,
                    content_type,
                    media_hint,
                    hashtags,
                    cta,
                    status,
                    now,
                    now,
                ),
            )
            return int(cur.lastrowid)

    def list_content_items(
        self,
        channel_id: int | None = None,
        pillar: str | None = None,
        status: str | None = "ready",
        limit: int = 200,
    ) -> list[dict[str, Any]]:
        clauses: list[str] = []
        params: list[Any] = []
        if channel_id is not None:
            clauses.append("(channel_id = ? OR channel_id IS NULL)")
            params.append(channel_id)
        if pillar:
            clauses.append("pillar = ?")
            params.append(pillar)
        if status:
            clauses.append("status = ?")
            params.append(status)
        where = f"WHERE {' AND '.join(clauses)}" if clauses else ""
        params.append(limit)
        with self.connect() as conn:
            rows = conn.execute(
                f"""
                SELECT * FROM content_items
                {where}
                ORDER BY times_used ASC, updated_at DESC
                LIMIT ?
                """,
                params,
            ).fetchall()
            return [dict(r) for r in rows]

    def mark_content_used(self, item_id: int) -> None:
        with self.connect() as conn:
            conn.execute(
                """
                UPDATE content_items
                SET times_used = times_used + 1,
                    last_used_at = ?,
                    updated_at = ?
                WHERE id = ?
                """,
                (_now(), _now(), item_id),
            )

    def delete_content_item(self, item_id: int) -> None:
        with self.connect() as conn:
            conn.execute("DELETE FROM content_items WHERE id = ?", (item_id,))

    def count_global_templates(self) -> int:
        with self.connect() as conn:
            row = conn.execute(
                "SELECT COUNT(*) AS c FROM content_items WHERE channel_id IS NULL"
            ).fetchone()
            return int(row["c"] if row else 0)

    # ── Checklist ─────────────────────────────────────────────

    def upsert_checklist_item(
        self,
        channel_id: int,
        task_date: str,
        task_key: str,
        title: str,
        description: str = "",
        category: str = "daily",
        priority: int = 2,
    ) -> int:
        now = _now()
        with self.connect() as conn:
            existing = conn.execute(
                """
                SELECT id FROM checklist_items
                WHERE channel_id = ? AND task_date = ? AND task_key = ?
                """,
                (channel_id, task_date, task_key),
            ).fetchone()
            if existing:
                return int(existing["id"])
            cur = conn.execute(
                """
                INSERT INTO checklist_items (
                    channel_id, task_date, task_key, title, description,
                    category, is_done, priority, created_at
                ) VALUES (?, ?, ?, ?, ?, ?, 0, ?, ?)
                """,
                (
                    channel_id,
                    task_date,
                    task_key,
                    title,
                    description,
                    category,
                    priority,
                    now,
                ),
            )
            return int(cur.lastrowid)

    def list_checklist(
        self, channel_id: int, task_date: str | None = None
    ) -> list[dict[str, Any]]:
        with self.connect() as conn:
            if task_date:
                rows = conn.execute(
                    """
                    SELECT * FROM checklist_items
                    WHERE channel_id = ? AND task_date = ?
                    ORDER BY priority ASC, id ASC
                    """,
                    (channel_id, task_date),
                ).fetchall()
            else:
                rows = conn.execute(
                    """
                    SELECT * FROM checklist_items
                    WHERE channel_id = ?
                    ORDER BY task_date DESC, priority ASC
                    LIMIT 100
                    """,
                    (channel_id,),
                ).fetchall()
            return [dict(r) for r in rows]

    def set_checklist_done(self, item_id: int, done: bool = True) -> None:
        with self.connect() as conn:
            conn.execute(
                """
                UPDATE checklist_items
                SET is_done = ?, done_at = ?
                WHERE id = ?
                """,
                (int(done), _now() if done else None, item_id),
            )

    def checklist_progress(self, channel_id: int, task_date: str) -> tuple[int, int]:
        with self.connect() as conn:
            row = conn.execute(
                """
                SELECT
                    SUM(CASE WHEN is_done = 1 THEN 1 ELSE 0 END) AS done_n,
                    COUNT(*) AS total
                FROM checklist_items
                WHERE channel_id = ? AND task_date = ?
                """,
                (channel_id, task_date),
            ).fetchone()
            return int(row["done_n"] or 0), int(row["total"] or 0)

    # ── Metrics ───────────────────────────────────────────────

    def upsert_metrics(
        self,
        channel_id: int,
        metric_date: str,
        followers: int = 0,
        reach: int = 0,
        engagement: int = 0,
        profile_views: int = 0,
        link_clicks: int = 0,
        notes: str = "",
    ) -> None:
        now = _now()
        with self.connect() as conn:
            conn.execute(
                """
                INSERT INTO channel_metrics (
                    channel_id, metric_date, followers, reach, engagement,
                    profile_views, link_clicks, notes, created_at
                ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
                ON CONFLICT(channel_id, metric_date) DO UPDATE SET
                    followers = excluded.followers,
                    reach = excluded.reach,
                    engagement = excluded.engagement,
                    profile_views = excluded.profile_views,
                    link_clicks = excluded.link_clicks,
                    notes = excluded.notes
                """,
                (
                    channel_id,
                    metric_date,
                    followers,
                    reach,
                    engagement,
                    profile_views,
                    link_clicks,
                    notes,
                    now,
                ),
            )

    def list_metrics(self, channel_id: int, limit: int = 30) -> list[dict[str, Any]]:
        with self.connect() as conn:
            rows = conn.execute(
                """
                SELECT * FROM channel_metrics
                WHERE channel_id = ?
                ORDER BY metric_date DESC
                LIMIT ?
                """,
                (channel_id, limit),
            ).fetchall()
            return [dict(r) for r in rows]

    # ── Health snapshots ──────────────────────────────────────

    def save_health_snapshot(
        self,
        channel_id: int,
        score: int,
        grade: str,
        details: dict,
        recommendations: list[str],
    ) -> int:
        with self.connect() as conn:
            cur = conn.execute(
                """
                INSERT INTO health_snapshots
                    (channel_id, score, grade, details, recommendations, created_at)
                VALUES (?, ?, ?, ?, ?, ?)
                """,
                (
                    channel_id,
                    score,
                    grade,
                    json.dumps(details, ensure_ascii=False),
                    json.dumps(recommendations, ensure_ascii=False),
                    _now(),
                ),
            )
            return int(cur.lastrowid)

    def latest_health(self, channel_id: int) -> Optional[dict[str, Any]]:
        with self.connect() as conn:
            row = conn.execute(
                """
                SELECT * FROM health_snapshots
                WHERE channel_id = ?
                ORDER BY id DESC LIMIT 1
                """,
                (channel_id,),
            ).fetchone()
            if not row:
                return None
            d = dict(row)
            d["details"] = json.loads(d.get("details") or "{}")
            d["recommendations"] = json.loads(d.get("recommendations") or "[]")
            return d

    # ── Safety + stats helpers ────────────────────────────────

    def add_safety_event(
        self,
        message: str,
        event_type: str = "info",
        account_id: int | None = None,
        channel_id: int | None = None,
    ) -> None:
        with self.connect() as conn:
            conn.execute(
                """
                INSERT INTO safety_events (account_id, channel_id, event_type, message, created_at)
                VALUES (?, ?, ?, ?, ?)
                """,
                (account_id, channel_id, event_type, message, _now()),
            )

    def count_published_on_date(
        self, account_id: int, day: str, page_id: int | None = None
    ) -> int:
        """day format YYYY-MM-DD"""
        with self.connect() as conn:
            if page_id is not None:
                row = conn.execute(
                    """
                    SELECT COUNT(*) AS c FROM posts
                    WHERE account_id = ?
                      AND page_id = ?
                      AND status = 'published'
                      AND substr(published_at, 1, 10) = ?
                    """,
                    (account_id, page_id, day),
                ).fetchone()
            else:
                row = conn.execute(
                    """
                    SELECT COUNT(*) AS c FROM posts
                    WHERE account_id = ?
                      AND status = 'published'
                      AND substr(published_at, 1, 10) = ?
                    """,
                    (account_id, day),
                ).fetchone()
            return int(row["c"] if row else 0)

    def last_published_at(
        self, account_id: int, page_id: int | None = None
    ) -> Optional[str]:
        with self.connect() as conn:
            if page_id is not None:
                row = conn.execute(
                    """
                    SELECT published_at FROM posts
                    WHERE account_id = ? AND page_id = ? AND status = 'published'
                      AND published_at IS NOT NULL
                    ORDER BY published_at DESC LIMIT 1
                    """,
                    (account_id, page_id),
                ).fetchone()
            else:
                row = conn.execute(
                    """
                    SELECT published_at FROM posts
                    WHERE account_id = ? AND status = 'published'
                      AND published_at IS NOT NULL
                    ORDER BY published_at DESC LIMIT 1
                    """,
                    (account_id,),
                ).fetchone()
            return row["published_at"] if row else None

    def count_failed_recent(
        self, account_id: int, hours: int = 24, page_id: int | None = None
    ) -> int:
        with self.connect() as conn:
            if page_id is not None:
                row = conn.execute(
                    """
                    SELECT COUNT(*) AS c FROM posts
                    WHERE account_id = ?
                      AND page_id = ?
                      AND status = 'failed'
                      AND updated_at >= datetime('now', ?)
                    """,
                    (account_id, page_id, f"-{hours} hours"),
                ).fetchone()
            else:
                row = conn.execute(
                    """
                    SELECT COUNT(*) AS c FROM posts
                    WHERE account_id = ?
                      AND status = 'failed'
                      AND updated_at >= datetime('now', ?)
                    """,
                    (account_id, f"-{hours} hours"),
                ).fetchone()
            return int(row["c"] if row else 0)

    def try_claim_post(
        self,
        post_id: int,
        allowed_statuses: tuple[str, ...] = ("scheduled", "pending", "draft", "failed"),
    ) -> bool:
        """Atomically transition post to 'publishing' to prevent concurrent double-publish."""
        placeholders = ",".join("?" for _ in allowed_statuses)
        with self.connect() as conn:
            cur = conn.execute(
                f"""
                UPDATE posts
                SET status = 'publishing', error_message = '', updated_at = ?
                WHERE id = ? AND status IN ({placeholders})
                """,
                (_now(), post_id, *allowed_statuses),
            )
            return cur.rowcount == 1

    def posts_in_range(
        self,
        account_id: int | None = None,
        channel_id: int | None = None,
        days: int = 7,
        status: str = "published",
    ) -> list[dict[str, Any]]:
        clauses = ["status = ?", "published_at >= datetime('now', ?)"]
        params: list[Any] = [status, f"-{days} days"]
        if account_id is not None:
            clauses.append("account_id = ?")
            params.append(account_id)
        if channel_id is not None:
            clauses.append("channel_id = ?")
            params.append(channel_id)
        where = " AND ".join(clauses)
        with self.connect() as conn:
            rows = conn.execute(
                f"SELECT * FROM posts WHERE {where} ORDER BY published_at DESC",
                params,
            ).fetchall()
            result = []
            for r in rows:
                d = dict(r)
                d["media_paths"] = json.loads(d.get("media_paths") or "[]")
                result.append(d)
            return result

    def get_page(self, page_id: int) -> Optional[dict[str, Any]]:
        with self.connect() as conn:
            row = conn.execute(
                "SELECT * FROM pages WHERE id = ?", (page_id,)
            ).fetchone()
            return dict(row) if row else None


_db_instance: Database | None = None
_db_lock = threading.Lock()


def get_db() -> Database:
    global _db_instance
    if _db_instance is None:
        with _db_lock:
            if _db_instance is None:
                _db_instance = Database()
    return _db_instance


def reset_db_instance(db_path: Path | str | None = None) -> Database:
    """Re-bind the global Database singleton (useful for isolated tests / path switches)."""
    global _db_instance
    with _db_lock:
        _db_instance = Database(db_path)
        return _db_instance

