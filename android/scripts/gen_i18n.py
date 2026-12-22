#!/usr/bin/env python3
"""从 Rust 端语言文件生成 Android 文案资源。

Rust 桌面端与 Android 端共用一套 158 条文案键：解析
`crates/downloader-app/src/i18n/locales/*.rs` 的 `match Key` 分支，
输出 `app/src/main/assets/i18n.json`（`{语言代码: {键: 文案}}`）。
修改任意一端文案后重新执行本脚本即可保持 17 种语言同步。
"""

from __future__ import annotations

import json
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
LOCALES = ROOT / "crates" / "downloader-app" / "src" / "i18n" / "locales"
OUT = ROOT / "android" / "app" / "src" / "main" / "assets" / "i18n.json"

# locale 文件名 -> BCP 47 语言代码（与 Rust `Language::code()` 一致）
LANGS = [
    ("zh_hans", "zh-Hans"),
    ("zh_hant", "zh-Hant"),
    ("en_us", "en-US"),
    ("en_gb", "en-GB"),
    ("ru", "ru"),
    ("ja", "ja"),
    ("ko", "ko"),
    ("ko_kp", "ko-KP"),
    ("fr", "fr"),
    ("vi", "vi"),
    ("th", "th"),
    ("id", "id"),
    ("ms", "ms"),
    ("fil", "fil"),
    ("my", "my"),
    ("km", "km"),
    ("lo", "lo"),
]

ARM = re.compile(r'(\w+)\s*=>\s*(?:\{\s*)?"((?:[^"\\]|\\.)*)"', re.S)


def unescape(raw: str) -> str:
    return (
        raw.replace("\\n", "\n")
        .replace("\\t", "\t")
        .replace('\\"', '"')
        .replace("\\\\", "\\")
    )


def parse_locale(path: Path) -> dict[str, str]:
    text = path.read_text(encoding="utf-8")
    body = text.split("match key", 1)[1]
    entries: dict[str, str] = {}
    for key, value in ARM.findall(body):
        if key in entries:
            raise SystemExit(f"{path.name}: 重复文案键 {key}")
        entries[key] = unescape(value)
    return entries


def main() -> None:
    result: dict[str, dict[str, str]] = {}
    reference_keys: set[str] | None = None
    for filename, code in LANGS:
        entries = parse_locale(LOCALES / f"{filename}.rs")
        if reference_keys is None:
            reference_keys = set(entries)
        elif set(entries) != reference_keys:
            missing = reference_keys - set(entries)
            extra = set(entries) - reference_keys
            raise SystemExit(f"{filename}.rs 键不一致，缺少 {missing}，多余 {extra}")
        if any(not v for v in entries.values()):
            empty = [k for k, v in entries.items() if not v]
            raise SystemExit(f"{filename}.rs 存在空文案: {empty}")
        result[code] = entries

    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text(
        json.dumps(result, ensure_ascii=False, separators=(",", ":")) + "\n",
        encoding="utf-8",
    )
    print(f"wrote {OUT.relative_to(ROOT)}: {len(result)} languages, {len(reference_keys)} keys")


if __name__ == "__main__":
    main()
