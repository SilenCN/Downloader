//! 多语言字体：按界面语言安排 CJK 字体回退顺序。
//!
//! 字体文件均为子集化产物（见 `scripts/build-fonts.py`）：
//! - 拉丁 / 西里尔：Noto Sans（覆盖英、法、越、俄等）
//! - 中日韩：Noto Sans CJK 简/繁/日/韩 子集（按当前语言优先）
//! - 东南亚：泰、老挝、缅甸、高棉
//!
//! egui 按字体族顺序逐字回退；切换语言时重建字体定义即可让汉字
//! 使用对应地区字形（简/繁/日/韩）。

use std::sync::Arc;

use eframe::egui::{Context, FontData, FontDefinitions, FontFamily};

use crate::i18n::Language;

const LATIN: &str = "noto_latin";
const SC: &str = "noto_sc";
const TC: &str = "noto_tc";
const JP: &str = "noto_jp";
const KR: &str = "noto_kr";
const THAI: &str = "noto_thai";
const LAO: &str = "noto_lao";
const MYANMAR: &str = "noto_myanmar";
const KHMER: &str = "noto_khmer";

/// 安装多语言字体到 egui 上下文（按语言排列 CJK 回退优先级）
pub fn install(ctx: &Context, lang: Language) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert(
        LATIN.to_owned(),
        Arc::new(FontData::from_static(include_bytes!(
            "../assets/fonts/NotoSans-LatinCyrillic.ttf"
        ))),
    );
    fonts.font_data.insert(
        SC.to_owned(),
        Arc::new(FontData::from_static(include_bytes!(
            "../assets/fonts/NotoSansSC-subset.ttf"
        ))),
    );
    fonts.font_data.insert(
        TC.to_owned(),
        Arc::new(FontData::from_static(include_bytes!(
            "../assets/fonts/NotoSansTC-subset.ttf"
        ))),
    );
    fonts.font_data.insert(
        JP.to_owned(),
        Arc::new(FontData::from_static(include_bytes!(
            "../assets/fonts/NotoSansJP-subset.ttf"
        ))),
    );
    fonts.font_data.insert(
        KR.to_owned(),
        Arc::new(FontData::from_static(include_bytes!(
            "../assets/fonts/NotoSansKR-subset.ttf"
        ))),
    );
    fonts.font_data.insert(
        THAI.to_owned(),
        Arc::new(FontData::from_static(include_bytes!(
            "../assets/fonts/NotoSansThai-Regular.ttf"
        ))),
    );
    fonts.font_data.insert(
        LAO.to_owned(),
        Arc::new(FontData::from_static(include_bytes!(
            "../assets/fonts/NotoSansLao-Regular.ttf"
        ))),
    );
    fonts.font_data.insert(
        MYANMAR.to_owned(),
        Arc::new(FontData::from_static(include_bytes!(
            "../assets/fonts/NotoSansMyanmar-Regular.ttf"
        ))),
    );
    fonts.font_data.insert(
        KHMER.to_owned(),
        Arc::new(FontData::from_static(include_bytes!(
            "../assets/fonts/NotoSansKhmer-Regular.ttf"
        ))),
    );

    let cjk: [&str; 4] = match lang {
        Language::ZhHans => [SC, TC, JP, KR],
        Language::ZhHant => [TC, SC, JP, KR],
        Language::Ja => [JP, SC, TC, KR],
        Language::Ko | Language::KoKp => [KR, SC, TC, JP],
        _ => [SC, JP, TC, KR],
    };
    let order = [
        LATIN, cjk[0], cjk[1], cjk[2], cjk[3], THAI, LAO, MYANMAR, KHMER,
    ];

    for family in [FontFamily::Proportional, FontFamily::Monospace] {
        let names = fonts.families.entry(family).or_default();
        for name in order.iter().rev() {
            names.insert(0, (*name).to_owned());
        }
    }
    ctx.set_fonts(fonts);
}
