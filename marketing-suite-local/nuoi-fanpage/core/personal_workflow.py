"""Local drafts and reminders for Facebook actions an operator completes manually."""

from datetime import datetime, timedelta, timezone
import json
import re
import sqlite3
from urllib.parse import parse_qs, urlsplit
from uuid import uuid4

from core.caption_studio import local_improve_caption


BANGKOK = timezone(timedelta(hours=7), "Asia/Bangkok")
FACEBOOK = "https://www.facebook.com"
HEYBAY_PAGE = FACEBOOK + "/heybayfanpage"
FACEBOOK_HOSTS = {"facebook.com", "www.facebook.com", "m.facebook.com", "mbasic.facebook.com"}
RESERVED_PROFILE_PATHS = {
    "bookmarks", "events", "friends", "gaming", "groups", "help", "home.php",
    "login", "marketplace", "me", "messages", "notifications", "pages", "photo",
    "photo.php", "photos", "reel", "reels", "settings", "share", "stories",
    "watch", "permalink.php", "story.php", "heybayfanpage",
}
HEYBAY_PAGE_IDS = {"100087854289960", "1161934023411730", "109150128681056"}
AGENT_SETTING = "personal_draft_agent"
AGENT_DEFAULTS = {"enabled": False, "owner": "", "profile_url": "", "topic": "", "reminder_time": "18:30"}


class WorkflowConflict(ValueError):
    """A duplicate task or a stale state change."""


def required_text(body, key, label, max_length):
    value = body.get(key)
    if not isinstance(value, str) or not value.strip() or len(value.strip()) > max_length:
        raise ValueError(f"Nhập {label} (tối đa {max_length} ký tự).")
    return value.strip()


def record_id(body):
    value = body.get("id")
    if type(value) is not int or not 0 < value < 2**63:
        raise ValueError("Mã công việc không hợp lệ.")
    return value


def facebook_parts(value):
    url = urlsplit(value)
    if (
        url.scheme != "https"
        or url.netloc.lower() not in FACEBOOK_HOSTS
        or any(c.isspace() or c == "\\" for c in value)
    ):
        raise ValueError("Dùng link Facebook chính thức bắt đầu bằng https://.")
    return url.path.strip("/").split("/"), parse_qs(url.query)


def profile_key(parts, query):
    if parts == ["profile.php"]:
        ids = query.get("id", [])
        name = ids[0] if len(ids) == 1 and ids[0].isdigit() else ""
    elif len(parts) == 3 and parts[0] == "people":
        name = parts[2] if parts[2].isdigit() else ""
    else:
        name = parts[0].lower() if len(parts) == 1 else ""
    if name not in RESERVED_PROFILE_PATHS | HEYBAY_PAGE_IDS and re.fullmatch(r"[a-z0-9.]+", name):
        return name
    raise ValueError("Dán link trang cá nhân cụ thể của tài khoản.")


def profile_url(value):
    name = profile_key(*facebook_parts(value))
    return f"{FACEBOOK}/profile.php?id={name}" if name.isdigit() else f"{FACEBOOK}/{name}"


def post_permalink(value, owner_url):
    parts, query = facebook_parts(value)
    owner = profile_key(*facebook_parts(owner_url))
    if len(parts) in (3, 5) and parts[-2] == "posts":
        author = profile_key(parts[:-2], query)
        post_id = parts[-1]
    elif parts in (["permalink.php"], ["story.php"]):
        authors, ids = query.get("id", []), query.get("story_fbid", [])
        author = authors[0].lower() if len(authors) == 1 else ""
        post_id = ids[0] if len(ids) == 1 else ""
    else:
        author, post_id = "", ""
    if author != owner or not re.fullmatch(r"[0-9]+|pfbid[A-Za-z0-9]+", post_id):
        raise ValueError("Dán link bài đã đăng có cùng tên hoặc ID với trang cá nhân đã lưu.")
    if owner.isdigit():
        return f"{FACEBOOK}/permalink.php?story_fbid={post_id}&id={owner}"
    return f"{FACEBOOK}/{owner}/posts/{post_id}"


def destination_url(body, kind):
    if kind == "page":
        return HEYBAY_PAGE
    value = required_text(body, "destination_url", "link đích", 2048)
    if kind == "friend":
        return profile_url(value)
    parts, _ = facebook_parts(value)
    if len(parts) == 2 and parts[0] == "groups" and re.fullmatch(r"[a-zA-Z0-9._-]+", parts[1]):
        if parts[1].lower() not in {"create", "discover", "feed", "joins", "search", "your_groups"}:
            return f"{FACEBOOK}/groups/{parts[1].lower()}"
    raise ValueError("Dán link trang của nhóm Facebook đã chọn.")


class PersonalWorkflow:
    def __init__(self, database):
        self.db = database

    @staticmethod
    def caption(body):
        source = required_text(body, "caption", "nội dung nháp", 10000)
        # Keep the operator's facts and voice. The generic hooks can invent personal anecdotes.
        return {"caption": local_improve_caption(source, add_hook=False, add_cta=False)}

    def drafts(self):
        with self.db.connect() as conn:
            rows = conn.execute("SELECT * FROM profile_drafts ORDER BY scheduled_at, id").fetchall()
        return {"drafts": [dict(row) for row in rows]}

    def agent_settings(self):
        day = datetime.now(BANGKOK).date().isoformat()
        settings = json.loads(self.db.get_setting(AGENT_SETTING, "{}"))
        prepared = bool(self.db.get_setting(f"{AGENT_SETTING}:{day}"))
        return {**AGENT_DEFAULTS, **settings, "day": day, "prepared": prepared}

    def change_agent(self, body):
        action = body.get("action")
        if action == "configure":
            enabled = body.get("enabled") is True
            owner = body.get("owner") or ""
            profile = body.get("profile_url") or ""
            if enabled or owner or profile:
                owner = " ".join(required_text(body, "owner", "tên người phụ trách", 100).split())
                profile = profile_url(required_text(body, "profile_url", "link trang cá nhân", 2048))
            topic = body.get("topic", "")
            if not isinstance(topic, str) or len(topic.strip()) > 140:
                raise ValueError("Chủ đề tối đa 140 ký tự.")
            reminder = body.get("reminder_time") or AGENT_DEFAULTS["reminder_time"]
            if not isinstance(reminder, str) or not re.fullmatch(r"(?:[01]\d|2[0-3]):[0-5]\d", reminder, re.ASCII):
                raise ValueError("Nhập giờ nhắc theo giờ Việt Nam.")
            settings = {
                "enabled": enabled, "owner": owner, "profile_url": profile, "topic": topic.strip(),
                "reminder_time": reminder, "revision": uuid4().hex,
            }
            self.db.set_setting(AGENT_SETTING, json.dumps(settings, ensure_ascii=False))
            return self.agent_settings()
        if action != "prepare":
            raise ValueError("Thao tác soạn tự động không hợp lệ.")
        day = datetime.now(BANGKOK).date().isoformat()
        if body.get("day") != day:
            raise WorkflowConflict("Đã sang ngày khác. Tải lại lịch soạn.")
        caption = required_text(body, "caption", "nội dung nháp", 1200)
        with self.db.connect() as conn:
            conn.execute("BEGIN IMMEDIATE")
            row = conn.execute("SELECT value FROM app_settings WHERE key = ?", (AGENT_SETTING,)).fetchone()
            settings = json.loads(row["value"]) if row else AGENT_DEFAULTS
            if not settings["enabled"] or settings.get("revision") != body.get("revision"):
                raise WorkflowConflict("Cài đặt soạn tự động đã thay đổi.")
            claimed = conn.execute(
                "INSERT OR IGNORE INTO app_settings (key, value, updated_at) VALUES (?, ?, ?)",
                (f"{AGENT_SETTING}:{day}", "prepared", day),
            )
            if not claimed.rowcount:
                return {"created": False}
            fields = self.draft_fields({
                **settings, "caption": caption, "scheduled_at": f"{day}T{settings['reminder_time']}",
            })
            conn.execute(
                "INSERT INTO profile_drafts (owner, profile_url, caption, scheduled_at) VALUES (?, ?, ?, ?)",
                fields,
            )
            return {"created": True}

    def change_draft(self, body):
        action = body.get("action")
        with self.db.connect() as conn:
            # Lock before reading a revision so a second request cannot overwrite a newer decision.
            conn.execute("BEGIN IMMEDIATE")
            if action == "create":
                draft_id = conn.execute(
                    "INSERT INTO profile_drafts (owner, profile_url, caption, scheduled_at) VALUES (?, ?, ?, ?)",
                    self.draft_fields(body),
                ).lastrowid
            elif action in ("edit", "approve", "confirm"):
                draft_id = record_id(body)
                draft = conn.execute("SELECT * FROM profile_drafts WHERE id = ?", (draft_id,)).fetchone()
                if draft is None:
                    raise ValueError("Không tìm thấy bản nháp.")
                if draft["revision"] != body.get("revision") or draft["status"] == "published":
                    raise WorkflowConflict("Bản nháp đã thay đổi. Tải lại trước khi thao tác.")
                if action == "edit":
                    conn.execute(
                        """UPDATE profile_drafts SET owner = ?, profile_url = ?, caption = ?, scheduled_at = ?,
                           status = 'draft', revision = revision + 1 WHERE id = ?""",
                        (*self.draft_fields(body), draft_id),
                    )
                elif action == "approve" and draft["status"] == "draft":
                    conn.execute(
                        "UPDATE profile_drafts SET status = 'approved', revision = revision + 1 WHERE id = ?",
                        (draft_id,),
                    )
                elif action == "confirm" and draft["status"] == "approved":
                    if body.get("posted_by_owner") is not True:
                        raise ValueError("Xác nhận chủ tài khoản đã đăng và đã kiểm tra đối tượng xem.")
                    link = post_permalink(required_text(body, "permalink", "link bài đã đăng", 2048), draft["profile_url"])
                    try:
                        conn.execute(
                            """UPDATE profile_drafts SET permalink = ?, confirmed_at = ?,
                               status = 'published', revision = revision + 1 WHERE id = ?""",
                            (link, datetime.now(BANGKOK).isoformat(timespec="seconds"), draft_id),
                        )
                    except sqlite3.IntegrityError as exc:
                        raise WorkflowConflict("Link bài này đã được xác nhận cho một bản nháp.") from exc
                else:
                    raise ValueError("Thao tác không phù hợp với trạng thái bản nháp.")
            else:
                raise ValueError("Thao tác bản nháp không hợp lệ.")
            return {"draft": dict(conn.execute("SELECT * FROM profile_drafts WHERE id = ?", (draft_id,)).fetchone())}

    @staticmethod
    def draft_fields(body):
        owner = " ".join(required_text(body, "owner", "tên người phụ trách", 100).split())
        profile = profile_url(required_text(body, "profile_url", "link trang cá nhân", 2048))
        caption = required_text(body, "caption", "nội dung nháp", 10000)
        time = required_text(body, "scheduled_at", "giờ nhắc", 16)
        if not re.fullmatch(r"[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}", time):
            raise ValueError("Nhập giờ nhắc theo giờ Việt Nam.")
        try:
            scheduled = datetime.fromisoformat(time).replace(tzinfo=BANGKOK)
        except ValueError as exc:
            raise ValueError("Giờ nhắc không hợp lệ.") from exc
        return owner, profile, caption, scheduled.isoformat(timespec="minutes")

    def invites(self):
        with self.db.connect() as conn:
            rows = conn.execute(
                "SELECT id, owner, kind, destination_url, status FROM invite_tasks ORDER BY id DESC"
            ).fetchall()
        return {"tasks": [dict(row) for row in rows]}

    def change_invite(self, body):
        action = body.get("action")
        with self.db.connect() as conn:
            if action == "create":
                owner = " ".join(required_text(body, "owner", "tên người phụ trách", 100).split())
                kind = body.get("kind")
                if kind not in ("page", "group", "friend"):
                    raise ValueError("Chọn loại lời mời.")
                destination = destination_url(body, kind)
                cursor = conn.execute(
                    """INSERT INTO invite_tasks (owner, owner_key, kind, destination_url) VALUES (?, ?, ?, ?)
                       ON CONFLICT(owner_key, kind, destination_url) DO NOTHING""",
                    (owner, owner.casefold(), kind, destination),
                )
                if not cursor.rowcount:
                    raise WorkflowConflict("Người phụ trách đã có việc mời đến đích này.")
                task_id = cursor.lastrowid
            elif action in ("open", "done", "unavailable"):
                task_id = record_id(body)
                if action == "open":
                    cursor = conn.execute(
                        "UPDATE invite_tasks SET status = 'in_progress' WHERE id = ? AND status IN ('pending', 'in_progress')",
                        (task_id,),
                    )
                else:
                    cursor = conn.execute(
                        "UPDATE invite_tasks SET status = ? WHERE id = ? AND status = 'in_progress'",
                        (action, task_id),
                    )
                if not cursor.rowcount:
                    raise WorkflowConflict("Việc mời đã thay đổi. Tải lại trước khi thao tác.")
            else:
                raise ValueError("Thao tác lời mời không hợp lệ.")
            row = conn.execute(
                "SELECT id, owner, kind, destination_url, status FROM invite_tasks WHERE id = ?", (task_id,)
            ).fetchone()
            return {"task": dict(row)}
