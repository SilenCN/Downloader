#!/usr/bin/env python3
"""构建浏览器扩展产物。

同一份源码（browser-extension/src）会生成两套可直接加载的扩展目录：
  - chrome-extension/   Chromium 系（Chrome / Edge / Brave / Opera / Vivaldi / Arc / 360 / QQ ...）
  - firefox-extension/  Firefox 115+

用法：
  python3 browser-extension/build.py          # 只生成目录
  python3 browser-extension/build.py --zip    # 同时输出 dist/*.zip 安装包
"""

from __future__ import annotations

import argparse
import json
import shutil
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent
REPO = ROOT.parent
SRC = ROOT / "src"

TARGETS = [
    {
        "name": "chromium",
        "manifest": ROOT / "manifest.chromium.json",
        "out": REPO / "chrome-extension",
    },
    {
        "name": "firefox",
        "manifest": ROOT / "manifest.firefox.json",
        "out": REPO / "firefox-extension",
    },
]

SHARED_FILES = ["background.js", "i18n.js", "popup.html", "popup.js", "icon.png"]


def load_manifest(path: Path) -> dict:
    return json.loads(path.read_text(encoding="utf-8"))


def write_zip(manifest: dict, out_dir: Path, name: str) -> Path:
    dist = REPO / "dist"
    dist.mkdir(exist_ok=True)
    version = manifest["version"]
    zip_path = dist / f"downloader-extension-{name}-v{version}.zip"
    with zipfile.ZipFile(zip_path, "w", zipfile.ZIP_DEFLATED) as zf:
        for file in sorted(out_dir.rglob("*")):
            if file.is_file():
                zf.write(file, file.relative_to(out_dir).as_posix())
    return zip_path


def build_target(target: dict, make_zip: bool) -> None:
    manifest = load_manifest(target["manifest"])
    out_dir: Path = target["out"]
    if out_dir.exists():
        shutil.rmtree(out_dir)
    out_dir.mkdir(parents=True)

    for file_name in SHARED_FILES:
        source = SRC / file_name
        if not source.is_file():
            raise FileNotFoundError(f"缺少扩展源文件: {source}")
        shutil.copy2(source, out_dir / file_name)

    (out_dir / "manifest.json").write_text(
        json.dumps(manifest, ensure_ascii=False, indent=2) + "\n",
        encoding="utf-8",
    )

    message = f"[build] {target['name']}: {out_dir.relative_to(REPO)} (v{manifest['version']})"
    if make_zip:
        zip_path = write_zip(manifest, out_dir, target["name"])
        message += f" -> {zip_path.relative_to(REPO)}"
    print(message)


def main() -> None:
    parser = argparse.ArgumentParser(description="构建 Downloader 浏览器扩展")
    parser.add_argument("--zip", action="store_true", help="同时生成 dist/ 下的 zip 安装包")
    args = parser.parse_args()

    versions = {load_manifest(t["manifest"])["version"] for t in TARGETS}
    if len(versions) != 1:
        raise SystemExit(f"两份 manifest 版本号不一致: {sorted(versions)}")

    for target in TARGETS:
        build_target(target, args.zip)


if __name__ == "__main__":
    main()
