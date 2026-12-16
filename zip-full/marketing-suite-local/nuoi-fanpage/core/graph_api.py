"""
Official Meta Graph API client for Page publishing.

This is the **recommended / policy-aligned** path for posting to Facebook Pages.
Docs: https://developers.facebook.com/docs/graph-api/
"""

from __future__ import annotations

import json
from pathlib import Path
from typing import Any, Optional
from urllib.error import HTTPError, URLError
from urllib.parse import urlencode
from urllib.request import Request, urlopen

from config import settings
from core.logger import get_activity_logger


class GraphAPIError(RuntimeError):
    def __init__(self, message: str, payload: Any = None) -> None:
        super().__init__(message)
        self.payload = payload


class GraphAPIClient:
    """Minimal Graph API wrapper (stdlib only — no extra deps)."""

    def __init__(self, access_token: str, api_version: str | None = None) -> None:
        if not access_token or not access_token.strip():
            raise ValueError("Page access token is required.")
        self.token = access_token.strip()
        self.version = (api_version or settings.GRAPH_API_VERSION).strip()
        self.base = f"https://graph.facebook.com/{self.version}"
        self.log = get_activity_logger()

    def _request(
        self,
        method: str,
        path: str,
        params: dict | None = None,
        data: dict | None = None,
        files: dict[str, Path] | None = None,
    ) -> dict:
        params = dict(params or {})
        params["access_token"] = self.token
        url = f"{self.base}/{path.lstrip('/')}"
        if method.upper() == "GET":
            full = f"{url}?{urlencode(params)}"
            req = Request(full, method="GET")
            body = None
        elif files:
            # multipart for photo upload
            import uuid

            boundary = uuid.uuid4().hex
            fields = {**(data or {}), **params}
            fields["access_token"] = self.token
            body_bytes = self._encode_multipart(fields, files, boundary)
            req = Request(url, data=body_bytes, method="POST")
            req.add_header(
                "Content-Type", f"multipart/form-data; boundary={boundary}"
            )
        else:
            payload = {**(data or {}), **params}
            body = urlencode(payload).encode("utf-8")
            req = Request(url, data=body, method=method.upper())
            req.add_header("Content-Type", "application/x-www-form-urlencoded")

        try:
            with urlopen(req, timeout=90) as resp:
                raw = resp.read().decode("utf-8", errors="replace")
        except HTTPError as exc:
            err_body = exc.read().decode("utf-8", errors="replace")
            try:
                parsed = json.loads(err_body)
                msg = parsed.get("error", {}).get("message") or err_body
            except json.JSONDecodeError:
                parsed, msg = err_body, err_body
            raise GraphAPIError(f"Graph API HTTP {exc.code}: {msg}", parsed) from exc
        except URLError as exc:
            raise GraphAPIError(f"Network error calling Graph API: {exc}") from exc

        try:
            result = json.loads(raw) if raw else {}
        except json.JSONDecodeError as exc:
            raise GraphAPIError(f"Invalid JSON from Graph API: {raw[:300]}") from exc

        if isinstance(result, dict) and result.get("error"):
            raise GraphAPIError(
                result["error"].get("message", str(result["error"])), result
            )
        return result if isinstance(result, dict) else {"data": result}

    @staticmethod
    def _encode_multipart(
        fields: dict, files: dict[str, Path], boundary: str
    ) -> bytes:
        lines: list[bytes] = []
        for key, value in fields.items():
            lines.append(f"--{boundary}".encode())
            lines.append(f'Content-Disposition: form-data; name="{key}"'.encode())
            lines.append(b"")
            lines.append(str(value).encode("utf-8"))
        for field_name, path in files.items():
            p = Path(path)
            lines.append(f"--{boundary}".encode())
            lines.append(
                (
                    f'Content-Disposition: form-data; name="{field_name}"; '
                    f'filename="{p.name}"'
                ).encode()
            )
            lines.append(b"Content-Type: application/octet-stream")
            lines.append(b"")
            lines.append(p.read_bytes())
        lines.append(f"--{boundary}--".encode())
        lines.append(b"")
        return b"\r\n".join(lines)

    def debug_token_ok(self) -> dict:
        """Lightweight call to validate token via /me."""
        return self._request("GET", "me", params={"fields": "id,name"})

    def get_page(self, page_id: str) -> dict:
        return self._request(
            "GET", page_id, params={"fields": "id,name,link,fan_count"}
        )

    def publish_text(
        self,
        page_id: str,
        message: str,
        link: str = "",
        published: bool = True,
        scheduled_publish_time: int | None = None,
    ) -> dict:
        data: dict[str, Any] = {"message": message or ""}
        if link:
            data["link"] = link
        if scheduled_publish_time:
            data["published"] = "false"
            data["scheduled_publish_time"] = str(int(scheduled_publish_time))
        else:
            data["published"] = "true" if published else "false"
        return self._request("POST", f"{page_id}/feed", data=data)

    def publish_photo(
        self,
        page_id: str,
        image_path: str | Path,
        caption: str = "",
        published: bool = True,
    ) -> dict:
        path = Path(image_path)
        if not path.is_file():
            raise GraphAPIError(f"Image not found: {path}")
        return self._request(
            "POST",
            f"{page_id}/photos",
            data={
                "caption": caption or "",
                "published": "true" if published else "false",
            },
            files={"source": path},
        )

    def publish_post_bundle(
        self,
        page_id: str,
        message: str,
        media_paths: list[str] | None = None,
        link: str = "",
        scheduled_publish_time: int | None = None,
    ) -> dict:
        """
        Publish using official endpoints:
        - 1 image → /photos (immediate only; scheduled uses /feed text+link best-effort)
        - multi image → unpublished photos + feed attached_media
        - text/link → /feed (supports scheduled_publish_time unix)
        """
        media = [p for p in (media_paths or []) if p and Path(p).is_file()]
        images = [
            p
            for p in media
            if Path(p).suffix.lower() in {".jpg", ".jpeg", ".png", ".gif", ".webp"}
        ]
        videos = [
            p
            for p in media
            if Path(p).suffix.lower() in {".mp4", ".mov", ".avi"}
        ]

        # Native FB scheduling only reliably on /feed (text/link)
        if scheduled_publish_time and not images and not videos:
            return self.publish_text(
                page_id,
                message,
                link=link,
                scheduled_publish_time=scheduled_publish_time,
            )

        if images and not videos and not link and not scheduled_publish_time:
            if len(images) == 1:
                return self.publish_photo(page_id, images[0], caption=message)
            media_fbids = []
            for img in images[:10]:
                res = self._request(
                    "POST",
                    f"{page_id}/photos",
                    data={"published": "false", "caption": ""},
                    files={"source": Path(img)},
                )
                if res.get("id"):
                    media_fbids.append(res["id"])
            data: dict[str, Any] = {"message": message or ""}
            for i, fb_id in enumerate(media_fbids):
                data[f"attached_media[{i}]"] = json.dumps({"media_fbid": fb_id})
            return self._request("POST", f"{page_id}/feed", data=data)

        if videos and not images:
            raise GraphAPIError(
                "Video qua Graph API cần upload nâng cao. "
                "Hãy đăng video trên Facebook UI, hoặc tách caption text trước."
            )

        return self.publish_text(
            page_id,
            message,
            link=link,
            scheduled_publish_time=scheduled_publish_time,
        )


def test_page_token(token: str, page_id: str = "") -> dict[str, Any]:
    client = GraphAPIClient(token)
    me = client.debug_token_ok()
    page = client.get_page(page_id) if page_id else None
    return {"me": me, "page": page}
