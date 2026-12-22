#!/usr/bin/env python3
"""构建多语言界面所需的子集字体（输出到 crates/downloader-app/assets/fonts）。

依赖系统 Noto 字体（Debian/Ubuntu: fonts-noto-core fonts-noto-cjk）与 fontTools：
  python3 scripts/build-fonts.py

产物（同时生成 Bold 版本：*-Bold*）：
  NotoSans-LatinCyrillic.ttf  Noto Sans（拉丁 / 西里尔 / 越南语）
  NotoSansSC-subset.ttf       简体中文子集（基线字表 + 界面文案）
  NotoSansTC-subset.ttf       繁体中文子集（Big5 常用字 + 界面文案）
  NotoSansJP-subset.ttf       日文子集（JIS 常用汉字 + 假名 + 界面文案）
  NotoSansKR-subset.ttf       韩文子集（全部现代音节 + 界面文案）
  NotoSansThai/Lao/Myanmar/Khmer-Regular.ttf  东南亚文字（原样复制）
"""

from __future__ import annotations

import shutil
import sys
from pathlib import Path

from fontTools import subset
from fontTools.ttLib import TTFont

ROOT = Path(__file__).resolve().parent.parent
APP_SRC = ROOT / "crates" / "downloader-app" / "src"
LOCALES = APP_SRC / "i18n" / "locales"
OUT_DIR = ROOT / "crates" / "downloader-app" / "assets" / "fonts"
SC_BASE_FILE = ROOT / "scripts" / "font-charsets" / "sc.txt"

NOTO_TRUETYPE = Path("/usr/share/fonts/truetype/noto")
NOTO_CJK_TTC = Path("/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc")
NOTO_CJK_BOLD_TTC = Path("/usr/share/fonts/opentype/noto/NotoSansCJK-Bold.ttc")

# NotoSansCJK-Regular.ttc 内的字体序号
CJK_INDEX = {"jp": 0, "kr": 1, "sc": 2, "tc": 3}

# 界面使用的几何 / 标点符号，保证各 CJK 主字体都能渲染
SYMBOLS = "●○■□◆◇▶‖✓×＋…«»·—↓▲▤▦▣◉★☀"

# 各语言对应的界面源文件
LOCALE_FILES = {
    "zh_hans": "zh_hans.rs",
    "zh_hant": "zh_hant.rs",
    "en_us": "en_us.rs",
    "en_gb": "en_gb.rs",
    "ru": "ru.rs",
    "ja": "ja.rs",
    "ko": "ko.rs",
    "ko_kp": "ko_kp.rs",
    "fr": "fr.rs",
    "vi": "vi.rs",
    "th": "th.rs",
    "id": "id.rs",
    "ms": "ms.rs",
    "fil": "fil.rs",
    "my": "my.rs",
    "km": "km.rs",
    "lo": "lo.rs",
}


def text_chars(path: Path) -> set[str]:
    """提取 Rust 源文件中字符串里的非 ASCII 字符（跳过注释行）。"""
    chars: set[str] = set()
    for line in path.read_text(encoding="utf-8").splitlines():
        if line.strip().startswith("//"):
            continue
        chars.update(ch for ch in line if ord(ch) > 0x7F)
    return chars


def locale_chars(key: str) -> set[str]:
    return text_chars(LOCALES / LOCALE_FILES[key])


def all_locale_chars() -> set[str]:
    out: set[str] = set()
    for key in LOCALE_FILES:
        out |= locale_chars(key)
    return out


def big5_common() -> set[str]:
    """Big5 一级常用字（A440–C67E）。"""
    out: set[str] = set()
    for cp in range(0x4E00, 0xA000):
        ch = chr(cp)
        try:
            b = ch.encode("big5")
        except UnicodeEncodeError:
            continue
        if len(b) == 2 and 0xA440 <= ((b[0] << 8) | b[1]) <= 0xC67E:
            out.add(ch)
    return out


def jis_kanji() -> set[str]:
    """Shift-JIS 0x88–0x9F 区段的汉字（JIS 第一水准为主）。"""
    out: set[str] = set()
    for cp in range(0x4E00, 0xA000):
        ch = chr(cp)
        try:
            b = ch.encode("shift_jis")
        except UnicodeEncodeError:
            continue
        if len(b) == 2 and 0x88 <= b[0] <= 0x9F:
            out.add(ch)
    return out


def hangul_syllables() -> set[str]:
    """全部现代韩文音节（U+AC00–U+D7A3），覆盖韩语/朝鲜语文件名。"""
    return {chr(cp) for cp in range(0xAC00, 0xD7A4)}


def is_cjk_related(ch: str) -> bool:
    cp = ord(ch)
    return (
        0x2E80 <= cp <= 0x9FFF  # CJK 部首、标点、假名、汉字
        or 0xF900 <= cp <= 0xFAFF  # 兼容汉字
        or 0xFE30 <= cp <= 0xFE4F  # 兼容标点
        or 0xFF00 <= cp <= 0xFFEF  # 全角字符
        or 0x20000 <= cp <= 0x2FFFF  # 扩展 B 及以后
    )


def subset_font(src: Path, out: Path, chars: set[str], font_number: int | None = None) -> None:
    opts = subset.Options()
    opts.layout_features = ["*"]
    opts.name_IDs = ["*"]
    opts.name_languages = ["*"]
    opts.notdef_outline = True
    opts.recalc_bounds = True
    opts.drop_tables += ["DSIG"]

    font = TTFont(str(src), fontNumber=font_number if font_number is not None else -1)
    subsetter = subset.Subsetter(options=opts)
    subsetter.populate(text="".join(sorted(chars)))
    subsetter.subset(font)
    out.parent.mkdir(parents=True, exist_ok=True)
    font.save(str(out))


def build_cjk() -> None:
    base_sc = set(SC_BASE_FILE.read_text(encoding="utf-8").strip())
    symbols = set(SYMBOLS)
    ui_all = all_locale_chars()

    # 简体：基线字表 + 简体文案 + 符号（保证旧文案字符不丢失）
    sc_chars = base_sc | locale_chars("zh_hans") | symbols

    # 繁体：Big5 一级常用字 + 繁体文案字符 + 符号
    tc_chars = big5_common() | locale_chars("zh_hant") | symbols

    # 日文：JIS 汉字 + 全部平假名/片假名 + 日文文案 + 符号
    kana = {chr(cp) for cp in range(0x3040, 0x3100)} | set("・ー「」『』（）")
    jp_chars = jis_kanji() | kana | locale_chars("ja") | symbols

    # 韩文：全部现代音节 + 韩语/朝鲜语文案 + 符号
    kr_chars = hangul_syllables() | locale_chars("ko") | locale_chars("ko_kp") | symbols

    print(f"[fonts] SC {len(sc_chars)} chars, TC {len(tc_chars)}, JP {len(jp_chars)}, KR {len(kr_chars)}")
    for weight, src, suffix in [
        ("Regular", NOTO_CJK_TTC, ""),
        ("Bold", NOTO_CJK_BOLD_TTC, "-Bold"),
    ]:
        subset_font(src, OUT_DIR / f"NotoSansSC{suffix}-subset.ttf", sc_chars, CJK_INDEX["sc"])
        subset_font(src, OUT_DIR / f"NotoSansTC{suffix}-subset.ttf", tc_chars, CJK_INDEX["tc"])
        subset_font(src, OUT_DIR / f"NotoSansJP{suffix}-subset.ttf", jp_chars, CJK_INDEX["jp"])
        subset_font(src, OUT_DIR / f"NotoSansKR{suffix}-subset.ttf", kr_chars, CJK_INDEX["kr"])
        print(f"[fonts] CJK {weight} subsets written")


def is_kana(ch: str) -> bool:
    cp = ord(ch)
    return 0x3040 <= cp <= 0x30FF or 0x31F0 <= cp <= 0x31FF


def is_hangul(ch: str) -> bool:
    cp = ord(ch)
    return 0xAC00 <= cp <= 0xD7A3 or 0x1100 <= cp <= 0x11FF or 0x3130 <= cp <= 0x318F


def copy_plain_fonts() -> None:
    copies = {
        NOTO_TRUETYPE / "NotoSans-Regular.ttf": "NotoSans-LatinCyrillic.ttf",
        NOTO_TRUETYPE / "NotoSans-Bold.ttf": "NotoSans-LatinCyrillic-Bold.ttf",
        NOTO_TRUETYPE / "NotoSansThai-Regular.ttf": "NotoSansThai-Regular.ttf",
        NOTO_TRUETYPE / "NotoSansThai-Bold.ttf": "NotoSansThai-Bold.ttf",
        NOTO_TRUETYPE / "NotoSansLao-Regular.ttf": "NotoSansLao-Regular.ttf",
        NOTO_TRUETYPE / "NotoSansLao-Bold.ttf": "NotoSansLao-Bold.ttf",
        NOTO_TRUETYPE / "NotoSansMyanmar-Regular.ttf": "NotoSansMyanmar-Regular.ttf",
        NOTO_TRUETYPE / "NotoSansMyanmar-Bold.ttf": "NotoSansMyanmar-Bold.ttf",
        NOTO_TRUETYPE / "NotoSansKhmer-Regular.ttf": "NotoSansKhmer-Regular.ttf",
        NOTO_TRUETYPE / "NotoSansKhmer-Bold.ttf": "NotoSansKhmer-Bold.ttf",
    }
    for src, name in copies.items():
        if not src.is_file():
            raise FileNotFoundError(f"缺少系统字体: {src}")
        shutil.copy2(src, OUT_DIR / name)


def verify() -> int:
    """校验每种语言的文案字形都被该语言的字体链覆盖。"""
    def cmap(name: str) -> set[int]:
        font = TTFont(str(OUT_DIR / name))
        codes = set(font.getBestCmap().keys())
        font.close()
        return codes

    latin = cmap("NotoSans-LatinCyrillic.ttf")
    cjk = {k: cmap(f"NotoSans{n}-subset.ttf") for k, n in [
        ("sc", "SC"), ("tc", "TC"), ("jp", "JP"), ("kr", "KR")]}
    sea = (cmap("NotoSansThai-Regular.ttf") | cmap("NotoSansLao-Regular.ttf")
           | cmap("NotoSansMyanmar-Regular.ttf") | cmap("NotoSansKhmer-Regular.ttf"))

    chains = {
        "zh_hans": latin | cjk["sc"] | cjk["tc"] | cjk["jp"] | sea,
        "zh_hant": latin | cjk["tc"] | cjk["sc"] | cjk["jp"] | sea,
        "en_us": latin | cjk["sc"] | sea,
        "en_gb": latin | cjk["sc"] | sea,
        "ru": latin | cjk["sc"] | sea,
        "ja": latin | cjk["jp"] | cjk["sc"] | cjk["tc"] | sea,
        "ko": latin | cjk["kr"] | cjk["sc"] | sea,
        "ko_kp": latin | cjk["kr"] | cjk["sc"] | sea,
        "fr": latin | cjk["sc"] | sea,
        "vi": latin | cjk["sc"] | sea,
        "th": latin | cjk["sc"] | sea,
        "id": latin | cjk["sc"] | sea,
        "ms": latin | cjk["sc"] | sea,
        "fil": latin | cjk["sc"] | sea,
        "my": latin | cjk["sc"] | sea,
        "km": latin | cjk["sc"] | sea,
        "lo": latin | cjk["sc"] | sea,
    }
    missing = 0
    for key, chain in chains.items():
        chars = locale_chars(key)
        lost = sorted(ch for ch in chars if ord(ch) not in chain and ord(ch) >= 0x20)
        if lost:
            missing += len(lost)
            print(f"[verify] {key}: 缺字 {''.join(lost)!r}")
    if missing:
        print(f"[verify] FAILED: {missing} 个字符缺少字形")
    else:
        print("[verify] OK: 全部语言文案字形均被字体链覆盖")
    return missing


def main() -> int:
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    copy_plain_fonts()
    build_cjk()
    missing = verify()
    for f in sorted(OUT_DIR.glob("*.ttf")):
        print(f"  {f.name}: {f.stat().st_size / 1024:.0f} KB")
    return 1 if missing else 0


if __name__ == "__main__":
    sys.exit(main())
