"""Caption studio — local polish + optional SpaceXAI (xAI) rewrite."""

from __future__ import annotations

import os
import re
from typing import Optional


HOOKS = [
    "Bạn đang mắc sai lầm này với {niche}?",
    "3 điều về {niche} hầu hết người mới bỏ qua:",
    "Nếu chỉ còn 60 giây để nói về {niche}, mình sẽ nói thế này:",
    "Ngày trước mình cũng từng bí với {niche}…",
    "Checklist {niche} dùng được ngay hôm nay:",
]

CTAS = [
    "Comment 'MUON' nếu bạn muốn mình gửi thêm tip.",
    "Save bài này để xem lại khi cần.",
    "Tag 1 người đang cần nghe điều này.",
    "Inbox 'TUVAN' để mình hỗ trợ chi tiết (không spam).",
    "Bạn đang ở bước nào? Comment 1/2/3 nhé.",
]


def local_improve_caption(
    text: str,
    *,
    niche: str = "ngách của bạn",
    tone: str = "friendly",
    add_hook: bool = True,
    add_cta: bool = True,
    add_structure: bool = True,
) -> str:
    """Deterministic, offline caption polish (no API key needed)."""
    body = (text or "").strip()
    niche = niche.strip() or "ngách của bạn"

    if not body:
        body = f"Chia sẻ nhanh về {niche} mà mình muốn gửi tới bạn hôm nay."

    # Normalize whitespace
    body = re.sub(r"\n{3,}", "\n\n", body)
    body = re.sub(r"[ \t]+", " ", body)

    parts: list[str] = []
    if add_hook and not _starts_with_hook(body):
        hook = HOOKS[hash(body) % len(HOOKS)].format(niche=niche)
        parts.append(hook)

    if add_structure and len(body) > 40 and "\n" not in body:
        # Split long one-liner into short paragraphs
        sentences = re.split(r"(?<=[.!?…])\s+", body)
        if len(sentences) >= 3:
            body = "\n\n".join(sentences)
        else:
            body = body

    # Tone micro-tweaks
    if tone == "pro":
        body = body.replace("mình", "chúng tôi").replace("bạn ơi", "bạn")
    elif tone == "story":
        if not body.lower().startswith(("ngày", "hôm", "trước", "từng")):
            body = f"Câu chuyện thật:\n{body}"

    parts.append(body)

    if add_cta and not _has_cta(body):
        parts.append(CTAS[hash(body + niche) % len(CTAS)])

    result = "\n\n".join(p.strip() for p in parts if p.strip())
    return result.strip()


def suggest_hooks(niche: str = "ngách của bạn", n: int = 5) -> list[str]:
    niche = niche.strip() or "ngách của bạn"
    return [h.format(niche=niche) for h in HOOKS[:n]]


def suggest_ctas(n: int = 5) -> list[str]:
    return CTAS[:n]


def _starts_with_hook(text: str) -> bool:
    first = text.strip().split("\n", 1)[0].lower()
    keys = ("bạn", "3 ", "nếu", "ngày", "checklist", "sai lầm", "bí quyết")
    return any(first.startswith(k) or k in first[:40] for k in keys)


def _has_cta(text: str) -> bool:
    low = text.lower()
    return any(
        k in low
        for k in ("comment", "inbox", "save", "tag ", "đăng ký", "nhắn", "liên hệ")
    )


def ai_rewrite_caption(
    text: str,
    *,
    niche: str = "",
    goal: str = "tăng tương tác chân thật",
    api_key: Optional[str] = None,
) -> str:
    """
    Optional rewrite via SpaceXAI / xAI (OpenAI-compatible).
    Requires XAI_API_KEY and package `openai`.
    """
    key = api_key or os.getenv("XAI_API_KEY", "").strip()
    if not key:
        raise RuntimeError(
            "Chưa có XAI_API_KEY. Thêm key vào Cài đặt / biến môi trường, "
            "hoặc dùng 'Làm đẹp local' (không cần AI)."
        )
    try:
        from openai import OpenAI
    except ImportError as exc:
        raise RuntimeError("Cần cài: pip install openai") from exc

    client = OpenAI(api_key=key, base_url="https://api.x.ai/v1")
    prompt = f"""Bạn là chuyên gia content Facebook Page (tiếng Việt).
Viết lại caption nuôi kênh — chân thật, không spam, không all-caps, không quá nhiều emoji.
Ngách: {niche or "chung"}
Mục tiêu: {goal}
Giữ ý chính, thêm hook + CTA nhẹ nếu thiếu.
Chỉ trả về caption hoàn chỉnh, không giải thích.

Caption gốc:
{text}
"""
    # Prefer responses API; fallback to chat.completions
    try:
        resp = client.responses.create(model="grok-4.5", input=prompt)
        out = getattr(resp, "output_text", None) or ""
        if out.strip():
            return out.strip()
    except Exception:
        pass

    chat = client.chat.completions.create(
        model="grok-4.5",
        messages=[
            {"role": "system", "content": "Bạn viết caption Facebook Page tiếng Việt chuyên nghiệp."},
            {"role": "user", "content": prompt},
        ],
        temperature=0.7,
    )
    return (chat.choices[0].message.content or "").strip()
