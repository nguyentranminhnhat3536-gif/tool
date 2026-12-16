"""Backup / restore local workspace (no secrets in git — user local only)."""

from __future__ import annotations

import json
import shutil
import zipfile
from datetime import datetime
from pathlib import Path

from config import settings


def backups_dir() -> Path:
    d = settings.DATA_DIR / "backups"
    d.mkdir(parents=True, exist_ok=True)
    return d


def create_backup(label: str = "") -> Path:
    """Zip DB + settings-relevant data (exclude huge browser profiles by default)."""
    stamp = datetime.now().strftime("%Y%m%d_%H%M%S")
    safe = "".join(c if c.isalnum() or c in "-_" else "_" for c in (label or "backup"))
    out = backups_dir() / f"nkfb_{stamp}_{safe}.zip"

    with zipfile.ZipFile(out, "w", compression=zipfile.ZIP_DEFLATED) as zf:
        db = settings.DB_PATH
        if db.exists():
            zf.write(db, arcname="fb_marketing.db")
        # lightweight metadata
        meta = {
            "created_at": stamp,
            "label": label,
            "app_version": settings.APP_VERSION,
            "includes_sessions": False,
        }
        zf.writestr("backup_meta.json", json.dumps(meta, ensure_ascii=False, indent=2))
        # optional small uploads index only (not all media — can be large)
        uploads = settings.UPLOADS_DIR
        if uploads.exists():
            for p in uploads.rglob("*"):
                if p.is_file() and p.stat().st_size <= 5_000_000:
                    zf.write(p, arcname=f"uploads/{p.relative_to(uploads).as_posix()}")
    return out


def restore_backup(zip_path: str | Path, *, include_uploads: bool = True) -> dict:
    path = Path(zip_path)
    if not path.is_file():
        raise FileNotFoundError(path)

    # Safety copy current db
    if settings.DB_PATH.exists():
        shutil.copy2(
            settings.DB_PATH,
            settings.DB_PATH.with_suffix(
                f".pre_restore_{datetime.now().strftime('%Y%m%d_%H%M%S')}.db"
            ),
        )

    with zipfile.ZipFile(path, "r") as zf:
        names = zf.namelist()
        if "fb_marketing.db" in names:
            target = settings.DB_PATH
            target.parent.mkdir(parents=True, exist_ok=True)
            with zf.open("fb_marketing.db") as src, open(target, "wb") as dst:
                dst.write(src.read())
        restored_uploads = 0
        if include_uploads:
            for name in names:
                if name.startswith("uploads/") and not name.endswith("/"):
                    dest = settings.UPLOADS_DIR / name[len("uploads/") :]
                    dest.parent.mkdir(parents=True, exist_ok=True)
                    with zf.open(name) as src, open(dest, "wb") as dst:
                        dst.write(src.read())
                    restored_uploads += 1
        meta = {}
        if "backup_meta.json" in names:
            meta = json.loads(zf.read("backup_meta.json").decode("utf-8"))

    return {"meta": meta, "uploads": restored_uploads, "db": str(settings.DB_PATH)}


def list_backups() -> list[Path]:
    return sorted(backups_dir().glob("nkfb_*.zip"), reverse=True)
