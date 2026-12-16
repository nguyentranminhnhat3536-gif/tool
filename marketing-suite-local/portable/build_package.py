"""Add the portable dashboard to the existing checked CLI bundle."""

import argparse
import hashlib
from pathlib import Path, PurePosixPath
import re
from tempfile import NamedTemporaryFile
from zipfile import ZIP_DEFLATED, ZipFile

SOURCE = Path(__file__).resolve().parent
APP_FILES = (
    "dashboard.py", "index.html", "dashboard.css", "dashboard.js",
    "MO-MARKETING-SUITE.bat", "HUONG-DAN.md",
)


def read_verified_bundle(archive):
    with ZipFile(archive) as zipped:
        roots = {PurePosixPath(name).parts[0] for name in zipped.namelist()}
        if len(roots) != 1 or zipped.testzip():
            raise ValueError("ZIP nguồn không hợp lệ.")
        prefix = roots.pop() + "/"
        manifest = zipped.read(prefix + "SHA256SUMS.txt").decode("utf-8").splitlines()
        content = {}
        for entry in manifest:
            digest, name = entry.split("  ", 1)
            if not re.fullmatch(r"[a-zA-Z0-9_./-]+", name) or set(PurePosixPath(name).parts) & {"/", ".."}:
                raise ValueError("Đường dẫn trong ZIP nguồn không hợp lệ.")
            data = zipped.read(prefix + name)
            if hashlib.sha256(data).hexdigest() != digest:
                raise ValueError(f"Mã SHA-256 không khớp cho {name}.")
            content[name] = data
    return content


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("base_zip", type=Path)
    parser.add_argument("output_zip", type=Path)
    args = parser.parse_args()
    output = args.output_zip.resolve()
    if output.exists():
        raise FileExistsError(output)
    content = read_verified_bundle(args.base_zip)
    content["HUONG-DAN-CLI.md"] = content.pop("HUONG-DAN.md").replace(
        b"# Marketing Suite", b"# Marketing Suite CLI", 1
    )
    for name in APP_FILES:
        data = (SOURCE / name).read_bytes()
        if name.endswith(".bat"):
            data = data.replace(b"\r\n", b"\n").replace(b"\n", b"\r\n")
        content[name] = data
    content["SHA256SUMS.txt"] = "".join(
        f"{hashlib.sha256(data).hexdigest()}  {name}\n" for name, data in sorted(content.items())
    ).encode("utf-8")
    with NamedTemporaryFile(dir=output.parent, suffix=".zip", delete=False) as temporary:
        temp = Path(temporary.name)
    try:
        with ZipFile(temp, "w", ZIP_DEFLATED) as archive:
            for name, data in sorted(content.items()):
                archive.writestr(f"{output.stem}/{name}", data)
        with ZipFile(temp) as archive:
            if archive.testzip() or any(archive.read(f"{output.stem}/{n}") != b for n, b in content.items()):
                raise ValueError("Lỗi kiểm tra ZIP đầu ra.")
        temp.rename(output)
    finally:
        temp.unlink(missing_ok=True)
    print(f"{output} ({len(content)} files, {output.stat().st_size} bytes)")


if __name__ == "__main__":
    main()
