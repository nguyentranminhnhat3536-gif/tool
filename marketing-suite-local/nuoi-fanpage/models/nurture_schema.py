"""Extra SQL schema + seed data for channel nurture features."""

NURTURE_SCHEMA = """
CREATE TABLE IF NOT EXISTS channels (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    account_id INTEGER NOT NULL,
    page_id INTEGER,
    name TEXT NOT NULL,
    niche TEXT DEFAULT '',
    audience TEXT DEFAULT '',
    mode TEXT DEFAULT 'grow',
    status TEXT DEFAULT 'active',
    goals TEXT DEFAULT '',
    content_pillars TEXT DEFAULT '[]',
    preferred_times TEXT DEFAULT '["09:00","12:30","19:30"]',
    max_posts_per_day INTEGER DEFAULT 2,
    min_hours_between_posts REAL DEFAULT 4.0,
    posts_per_week_target INTEGER DEFAULT 7,
    warmup_day INTEGER DEFAULT 0,
    notes TEXT DEFAULT '',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    FOREIGN KEY (account_id) REFERENCES accounts(id) ON DELETE CASCADE,
    FOREIGN KEY (page_id) REFERENCES pages(id) ON DELETE SET NULL
);

CREATE TABLE IF NOT EXISTS content_items (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    channel_id INTEGER,
    title TEXT NOT NULL,
    body TEXT DEFAULT '',
    pillar TEXT DEFAULT 'value',
    content_type TEXT DEFAULT 'post',
    media_hint TEXT DEFAULT '',
    hashtags TEXT DEFAULT '',
    cta TEXT DEFAULT '',
    status TEXT DEFAULT 'ready',
    times_used INTEGER DEFAULT 0,
    last_used_at TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    FOREIGN KEY (channel_id) REFERENCES channels(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS checklist_items (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    channel_id INTEGER NOT NULL,
    task_date TEXT NOT NULL,
    task_key TEXT NOT NULL,
    title TEXT NOT NULL,
    description TEXT DEFAULT '',
    category TEXT DEFAULT 'daily',
    is_done INTEGER DEFAULT 0,
    done_at TEXT,
    priority INTEGER DEFAULT 2,
    created_at TEXT NOT NULL,
    UNIQUE(channel_id, task_date, task_key),
    FOREIGN KEY (channel_id) REFERENCES channels(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS channel_metrics (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    channel_id INTEGER NOT NULL,
    metric_date TEXT NOT NULL,
    followers INTEGER DEFAULT 0,
    reach INTEGER DEFAULT 0,
    engagement INTEGER DEFAULT 0,
    profile_views INTEGER DEFAULT 0,
    link_clicks INTEGER DEFAULT 0,
    notes TEXT DEFAULT '',
    created_at TEXT NOT NULL,
    UNIQUE(channel_id, metric_date),
    FOREIGN KEY (channel_id) REFERENCES channels(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS health_snapshots (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    channel_id INTEGER NOT NULL,
    score INTEGER NOT NULL,
    grade TEXT DEFAULT 'C',
    details TEXT DEFAULT '{}',
    recommendations TEXT DEFAULT '[]',
    created_at TEXT NOT NULL,
    FOREIGN KEY (channel_id) REFERENCES channels(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS safety_events (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    account_id INTEGER,
    channel_id INTEGER,
    event_type TEXT NOT NULL,
    message TEXT NOT NULL,
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_channels_account ON channels(account_id);
CREATE INDEX IF NOT EXISTS idx_content_channel ON content_items(channel_id);
CREATE INDEX IF NOT EXISTS idx_checklist_date ON checklist_items(channel_id, task_date);
CREATE INDEX IF NOT EXISTS idx_metrics_channel ON channel_metrics(channel_id, metric_date);
"""

# Default Vietnamese content templates (generic business / personal brand)
SEED_TEMPLATES = [
    {
        "title": "Tip giá trị #1",
        "pillar": "value",
        "content_type": "post",
        "body": "3 điều mình ước biết sớm hơn về {niche}:\n\n1) ...\n2) ...\n3) ...\n\nBạn đang vướng ở bước nào nhất? Comment mình gợi ý thêm nhé.",
        "cta": "Comment số 1/2/3",
        "hashtags": "#meotips #kinhnghiem",
    },
    {
        "title": "Câu chuyện thật",
        "pillar": "story",
        "content_type": "post",
        "body": "Ngày đầu làm {niche}, mình suýt bỏ cuộc vì...\n\nNhưng sau 30 ngày kiên trì, kết quả thay đổi hoàn toàn.\n\nBài học: đừng tối ưu quá sớm — hãy làm đều trước.",
        "cta": "Tag 1 người đang cần nghe điều này",
        "hashtags": "#cauchuyen #hanhtrinh",
    },
    {
        "title": "Hỏi đáp tương tác",
        "pillar": "engagement",
        "content_type": "post",
        "body": "Poll nhanh cho ae theo dõi page:\n\nA. Muốn học {niche} bài bản\nB. Muốn bán hàng hiệu quả hơn\nC. Muốn tăng tương tác fanpage\n\nVote A/B/C bên dưới 👇",
        "cta": "Vote A/B/C",
        "hashtags": "#poll #tuongtac",
    },
    {
        "title": "Kiến thức ngắn",
        "pillar": "edu",
        "content_type": "post",
        "body": "Mini lesson {niche} (60 giây):\n\n✅ Làm gì\n❌ Tránh gì\n💡 Mẹo áp dụng ngay hôm nay\n\nSave bài này để xem lại khi cần.",
        "cta": "Save + Share",
        "hashtags": "#hoctap #knowledge",
    },
    {
        "title": "Behind the scene",
        "pillar": "bts",
        "content_type": "post",
        "body": "Hậu trường hôm nay của team {niche}:\n\nKhông chỉ là kết quả đẹp — mà là quy trình, kỷ luật và sự kiên nhẫn.\n\nBạn muốn xem thêm hậu trường phần nào?",
        "cta": "Comment 'HAUTRUONG'",
        "hashtags": "#behindthescenes #team",
    },
    {
        "title": "Soft promo",
        "pillar": "promo",
        "content_type": "post",
        "body": "Nếu bạn đang tìm giải pháp {niche} uy tín:\n\n• Rõ ràng quyền lợi\n• Hỗ trợ sau bán\n• Phù hợp người mới\n\nInbox 'TUVAN' để mình gửi thông tin chi tiết (không spam).",
        "cta": "Inbox TUVAN",
        "hashtags": "#tuvan #dichvu",
    },
    {
        "title": "Social proof",
        "pillar": "social_proof",
        "content_type": "post",
        "body": "Feedback từ khách/theo dõi tuần này ⭐\n\n\"...\" \n\nCảm ơn sự tin tưởng. Mình sẽ tiếp tục mang lại giá trị mỗi ngày cho cộng đồng {niche}.",
        "cta": "Bạn đã thử chưa?",
        "hashtags": "#review #feedback",
    },
    {
        "title": "Reel idea hook",
        "pillar": "value",
        "content_type": "reel",
        "body": "HOOK (3s đầu): \"Đừng làm {niche} kiểu này...\"\n\nScript:\n- Vấn đề phổ biến\n- Sai lầm\n- Cách đúng (3 bước)\n- CTA follow để xem part 2",
        "cta": "Follow để xem part 2",
        "hashtags": "#reels #shortvideo",
    },
    {
        "title": "Checklist nuôi kênh",
        "pillar": "edu",
        "content_type": "post",
        "body": "Checklist nuôi Fanpage khỏe (copy dùng ngay):\n\n☐ Đăng đều 5–7 bài/tuần\n☐ 1 bài value : 1 tương tác : 1 story\n☐ Trả lời comment < 2 giờ\n☐ Không spam link liên tục\n☐ Đo chỉ số mỗi cuối tuần\n\nPage anh/chị đang thiếu ô nào?",
        "cta": "Comment số ô còn thiếu",
        "hashtags": "#nuoikenh #fanpage",
    },
    {
        "title": "Chào buổi sáng",
        "pillar": "engagement",
        "content_type": "post",
        "body": "Chào buổi sáng cộng đồng {niche} ☀️\n\nHôm nay mục tiêu nhỏ của bạn là gì?\n\nMình bắt đầu ngày mới bằng 1 việc: _________\nCòn bạn?",
        "cta": "Comment mục tiêu hôm nay",
        "hashtags": "#goodmorning #dongluc",
    },
]
