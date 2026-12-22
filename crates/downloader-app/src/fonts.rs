//! 多语言字体：按界面语言安排 CJK 字体回退顺序，并提供常规 / 粗体两套字体族。
//!
//! 字体文件均为子集化产物（见 `scripts/build-fonts.py`）：
//! - 拉丁 / 西里尔：Noto Sans（覆盖英、法、越、俄等），含 Bold
//! - 中日韩：Noto Sans CJK 简/繁/日/韩 子集（按当前语言优先），含 Bold
//! - 东南亚：泰、老挝、缅甸、高棉，含 Bold
//!
//! egui 按字体族顺序逐字回退；切换语言时重建字体定义即可让汉字
//! 使用对应地区字形（简/繁/日/韩）。

use std::sync::Arc;

use eframe::egui::{Context, FontData, FontDefinitions, FontFamily};

use crate::i18n::Language;

/// 粗体字体族名称（`FontFamily::Name("bold".into())`）
pub const BOLD_FAMILY: &str = "bold";

const LATIN: &str = "noto_latin";
const SC: &str = "noto_sc";
const TC: &str = "noto_tc";
const JP: &str = "noto_jp";
const KR: &str = "noto_kr";
const THAI: &str = "noto_thai";
const LAO: &str = "noto_lao";
const MYANMAR: &str = "noto_myanmar";
const KHMER: &str = "noto_khmer";

const LATIN_B: &str = "noto_latin_bold";
const SC_B: &str = "noto_sc_bold";
const TC_B: &str = "noto_tc_bold";
const JP_B: &str = "noto_jp_bold";
const KR_B: &str = "noto_kr_bold";
const THAI_B: &str = "noto_thai_bold";
const LAO_B: &str = "noto_lao_bold";
const MYANMAR_B: &str = "noto_myanmar_bold";
const KHMER_B: &str = "noto_khmer_bold";

/// 安装多语言字体到 egui 上下文（按语言排列 CJK 回退优先级）
pub fn install(ctx: &Context, lang: Language) {
    let mut fonts = FontDefinitions::default();

    let files: [(&str, &'static [u8]); 18] = [
        (
            LATIN,
            include_bytes!("../assets/fonts/NotoSans-LatinCyrillic.ttf"),
        ),
        (SC, include_bytes!("../assets/fonts/NotoSansSC-subset.ttf")),
        (TC, include_bytes!("../assets/fonts/NotoSansTC-subset.ttf")),
        (JP, include_bytes!("../assets/fonts/NotoSansJP-subset.ttf")),
        (KR, include_bytes!("../assets/fonts/NotoSansKR-subset.ttf")),
        (
            THAI,
            include_bytes!("../assets/fonts/NotoSansThai-Regular.ttf"),
        ),
        (
            LAO,
            include_bytes!("../assets/fonts/NotoSansLao-Regular.ttf"),
        ),
        (
            MYANMAR,
            include_bytes!("../assets/fonts/NotoSansMyanmar-Regular.ttf"),
        ),
        (
            KHMER,
            include_bytes!("../assets/fonts/NotoSansKhmer-Regular.ttf"),
        ),
        (
            LATIN_B,
            include_bytes!("../assets/fonts/NotoSans-LatinCyrillic-Bold.ttf"),
        ),
        (
            SC_B,
            include_bytes!("../assets/fonts/NotoSansSC-Bold-subset.ttf"),
        ),
        (
            TC_B,
            include_bytes!("../assets/fonts/NotoSansTC-Bold-subset.ttf"),
        ),
        (
            JP_B,
            include_bytes!("../assets/fonts/NotoSansJP-Bold-subset.ttf"),
        ),
        (
            KR_B,
            include_bytes!("../assets/fonts/NotoSansKR-Bold-subset.ttf"),
        ),
        (
            THAI_B,
            include_bytes!("../assets/fonts/NotoSansThai-Bold.ttf"),
        ),
        (
            LAO_B,
            include_bytes!("../assets/fonts/NotoSansLao-Bold.ttf"),
        ),
        (
            MYANMAR_B,
            include_bytes!("../assets/fonts/NotoSansMyanmar-Bold.ttf"),
        ),
        (
            KHMER_B,
            include_bytes!("../assets/fonts/NotoSansKhmer-Bold.ttf"),
        ),
    ];
    for (name, bytes) in files {
        fonts
            .font_data
            .insert(name.to_owned(), Arc::new(FontData::from_static(bytes)));
    }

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

    // 粗体族与常规族使用相同的语言优先级，保证字重切换不改变字形选区
    let cjk_bold: [&str; 4] = match lang {
        Language::ZhHans => [SC_B, TC_B, JP_B, KR_B],
        Language::ZhHant => [TC_B, SC_B, JP_B, KR_B],
        Language::Ja => [JP_B, SC_B, TC_B, KR_B],
        Language::Ko | Language::KoKp => [KR_B, SC_B, TC_B, JP_B],
        _ => [SC_B, JP_B, TC_B, KR_B],
    };
    let bold_order = [
        LATIN_B,
        cjk_bold[0],
        cjk_bold[1],
        cjk_bold[2],
        cjk_bold[3],
        THAI_B,
        LAO_B,
        MYANMAR_B,
        KHMER_B,
    ];
    let bold_names = fonts
        .families
        .entry(FontFamily::Name(BOLD_FAMILY.into()))
        .or_default();
    for name in bold_order.iter().rev() {
        bold_names.insert(0, (*name).to_owned());
    }

    ctx.set_fonts(fonts);
}
