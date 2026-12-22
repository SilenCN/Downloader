//! 系统字体：运行时从操作系统字体库按界面语言挑选 CJK / 东南亚 / 拉丁字体。
//!
//! - 桌面：通过 `fontdb` 扫描系统已安装字体。
//! - Android：扫描 `/system/fonts`、`/product/fonts`、`/system_ext/fonts`。
//!
//! 不再随二进制内置字体文件。若当前语言的首选字体缺失，会退到候补列表，
//! 再到 egui 默认字体；缺少对应脚本的系统字体时界面可能显示方块。
//! 每个角色提供常规 / 粗体两套字体族（无粗体字形时退回常规字重）。

use std::sync::Arc;

use eframe::egui::{Context, FontData, FontDefinitions, FontFamily};
use fontdb::{Database, Stretch, Style, ID};

use crate::i18n::Language;

/// 粗体字体族名称（`FontFamily::Name("bold".into())`）
pub const BOLD_FAMILY: &str = "bold";

/// 拉丁 / 西里尔 / 越南语等通用字体候选（按优先级）
const LATIN_FAMILIES: &[&str] = &[
    "Noto Sans",
    "Noto Sans Display",
    "DejaVu Sans",
    "Liberation Sans",
    "Roboto",
    "Segoe UI",
    "Helvetica Neue",
    "SF Pro Text",
    "Arial",
    "Ubuntu",
    "Cantarell",
    "Inter",
    "Open Sans",
    "Lato",
    "Tahoma",
    "Verdana",
];

/// 泰文候选（按优先级）
const THAI_FAMILIES: &[&str] = &[
    "Noto Sans Thai",
    "Noto Sans Thai UI",
    "Noto Sans Thai Looped",
    "Tahoma",
    "Leelawadee UI",
    "Leelawadee",
    "Sarabun",
    "Garuda",
    "Loma",
    "Waree",
];

/// 老挝文候选（按优先级）
const LAO_FAMILIES: &[&str] = &[
    "Noto Sans Lao",
    "Noto Sans Lao UI",
    "Noto Sans Lao Looped",
    "Phetsarath OT",
    "Lao UI",
    "DokChampa",
    "Saysettha OT",
    "Lao Sangam MN",
];

/// 缅甸文候选（按优先级）
const MYANMAR_FAMILIES: &[&str] = &[
    "Noto Sans Myanmar",
    "Noto Sans Myanmar UI",
    "Myanmar Text",
    "Myanmar Sans Pro",
    "Padauk",
    "Myanmar MN",
];

/// 高棉文候选（按优先级）
const KHMER_FAMILIES: &[&str] = &[
    "Noto Sans Khmer",
    "Noto Sans Khmer UI",
    "Khmer OS System",
    "Khmer OS",
    "Khmer UI",
    "Khmer MN",
    "Khmer Sangam MN",
];

/// 按界面语言返回 CJK 字体候选（首位为对应地区字形）
fn cjk_families(lang: Language) -> &'static [&'static str] {
    match lang {
        Language::ZhHans => &[
            "Noto Sans CJK SC",
            "Noto Sans SC",
            "Source Han Sans SC",
            "Source Han Sans CN",
            "Microsoft YaHei UI",
            "Microsoft YaHei",
            "PingFang SC",
            "Hiragino Sans GB",
            "WenQuanYi Micro Hei",
            "WenQuanYi Zen Hei",
            "Droid Sans Fallback",
            "SimHei",
            "SimSun",
            "Arial Unicode MS",
            "Noto Sans CJK JP",
        ],
        Language::ZhHant => &[
            "Noto Sans CJK TC",
            "Noto Sans TC",
            "Source Han Sans TC",
            "Source Han Sans TW",
            "PingFang TC",
            "Microsoft JhengHei UI",
            "Microsoft JhengHei",
            "Heiti TC",
            "Noto Sans CJK HK",
            "Noto Sans HK",
            "Droid Sans Fallback",
            "Arial Unicode MS",
            "Noto Sans CJK SC",
        ],
        Language::Ja => &[
            "Noto Sans CJK JP",
            "Noto Sans JP",
            "Source Han Sans JP",
            "Hiragino Sans",
            "Hiragino Kaku Gothic ProN",
            "Yu Gothic UI",
            "Yu Gothic",
            "Meiryo",
            "MS Gothic",
            "Droid Sans Fallback",
            "Noto Sans CJK SC",
        ],
        Language::Ko | Language::KoKp => &[
            "Noto Sans CJK KR",
            "Noto Sans KR",
            "Source Han Sans KR",
            "Malgun Gothic",
            "Apple SD Gothic Neo",
            "NanumGothic",
            "Droid Sans Fallback",
            "Noto Sans CJK SC",
        ],
        _ => &[
            "Noto Sans CJK SC",
            "Noto Sans SC",
            "Source Han Sans SC",
            "Microsoft YaHei",
            "PingFang SC",
            "Noto Sans CJK JP",
            "Noto Sans CJK TC",
            "Noto Sans CJK KR",
            "WenQuanYi Micro Hei",
            "Droid Sans Fallback",
            "Arial Unicode MS",
        ],
    }
}

/// 无法按族名匹配时，用关键字在全部字体里兜底查找 CJK 字体
const CJK_KEYWORDS: &[&str] = &[
    "cjk",
    "source han",
    "noto sans sc",
    "noto sans tc",
    "noto sans jp",
    "noto sans kr",
    "noto sans hk",
    "yahei",
    "pingfang",
    "hiragino",
    "malgun",
    "nanum",
    "meiryo",
    "gothic",
    "mincho",
    "simsun",
    "simhei",
    "droid sans fallback",
    "wenquanyi",
    "arial unicode",
];

fn warn(msg: &str) {
    #[cfg(target_os = "android")]
    log::warn!("{msg}");
    #[cfg(not(target_os = "android"))]
    eprintln!("[Downloader] {msg}");
}

fn load_database() -> Database {
    let mut db = Database::new();
    #[cfg(target_os = "android")]
    {
        for dir in ["/system/fonts", "/product/fonts", "/system_ext/fonts"] {
            if std::path::Path::new(dir).is_dir() {
                db.load_fonts_dir(dir);
            }
        }
    }
    #[cfg(not(target_os = "android"))]
    {
        db.load_system_fonts();
    }
    db
}

/// 在给定族名候选里挑选最接近目标字重（常规 400 / 粗体 700）的正常体面
fn pick_face(db: &Database, families: &[&str], bold: bool) -> Option<ID> {
    let target = if bold { 700i32 } else { 400i32 };
    for family in families {
        let mut best: Option<(i32, ID)> = None;
        for face in db.faces() {
            if face.style != Style::Normal {
                continue;
            }
            if !face
                .families
                .iter()
                .any(|(name, _)| name.eq_ignore_ascii_case(family))
            {
                continue;
            }
            let mut score = (face.weight.0 as i32 - target).abs();
            if face.stretch != Stretch::Normal {
                score += 50;
            }
            if best.is_none_or(|(s, _)| score < s) {
                best = Some((score, face.id));
            }
        }
        if let Some((_, id)) = best {
            return Some(id);
        }
    }
    None
}

/// 兜底：按关键字匹配任意包含 CJK 字形的字体
fn scan_cjk_face(db: &Database, bold: bool) -> Option<ID> {
    let target = if bold { 700i32 } else { 400i32 };
    let mut best: Option<(i32, ID)> = None;
    for face in db.faces() {
        if face.style != Style::Normal {
            continue;
        }
        let matched = face.families.iter().any(|(name, _)| {
            let lower = name.to_ascii_lowercase();
            CJK_KEYWORDS.iter().any(|kw| lower.contains(kw))
        });
        if !matched {
            continue;
        }
        let mut score = (face.weight.0 as i32 - target).abs();
        if face.stretch != Stretch::Normal {
            score += 50;
        }
        if best.is_none_or(|(s, _)| score < s) {
            best = Some((score, face.id));
        }
    }
    best.map(|(_, id)| id)
}

/// 读取字体面数据，保留 TTC 内的 face 索引
fn load_face(db: &Database, id: ID) -> Option<Arc<FontData>> {
    db.with_face_data(id, |data, index| {
        let mut font = FontData::from_owned(data.to_vec());
        font.index = index;
        Arc::new(font)
    })
}

/// 为某个文字角色注册常规 / 粗体字体，并追加到回退链
fn add_role(
    fonts: &mut FontDefinitions,
    db: &Database,
    role: &str,
    families: &[&str],
    cjk_fallback: bool,
    chain: &mut Vec<String>,
    bold_chain: &mut Vec<String>,
) {
    let regular_id = pick_face(db, families, false)
        .or_else(|| cjk_fallback.then(|| scan_cjk_face(db, false)).flatten());
    let Some(regular) = regular_id.and_then(|id| load_face(db, id)) else {
        warn(&format!("未找到系统字体：{role}（候选 {families:?}）"));
        return;
    };
    let bold = pick_face(db, families, true)
        .or_else(|| cjk_fallback.then(|| scan_cjk_face(db, true)).flatten())
        .and_then(|id| load_face(db, id))
        .unwrap_or_else(|| regular.clone());

    let regular_name = format!("sys_{role}");
    let bold_name = format!("sys_{role}_bold");
    fonts.font_data.insert(regular_name.clone(), regular);
    fonts.font_data.insert(bold_name.clone(), bold);
    chain.push(regular_name);
    bold_chain.push(bold_name);
}

/// 安装系统字体到 egui 上下文（按语言选择 CJK 地区字形）
pub fn install(ctx: &Context, lang: Language) {
    let db = load_database();
    if db.is_empty() {
        warn("未发现任何系统字体，界面文字可能无法显示");
    }

    let mut fonts = FontDefinitions::default();
    let mut chain: Vec<String> = Vec::new();
    let mut bold_chain: Vec<String> = Vec::new();

    add_role(
        &mut fonts,
        &db,
        "latin",
        LATIN_FAMILIES,
        false,
        &mut chain,
        &mut bold_chain,
    );
    add_role(
        &mut fonts,
        &db,
        "cjk",
        cjk_families(lang),
        true,
        &mut chain,
        &mut bold_chain,
    );
    for (role, families) in [
        ("thai", THAI_FAMILIES),
        ("lao", LAO_FAMILIES),
        ("myanmar", MYANMAR_FAMILIES),
        ("khmer", KHMER_FAMILIES),
    ] {
        add_role(
            &mut fonts,
            &db,
            role,
            families,
            false,
            &mut chain,
            &mut bold_chain,
        );
    }

    // 系统字体排在最前（按顺序回退），egui 默认字体（Ubuntu / Hack / Emoji）留作兜底
    for family in [FontFamily::Proportional, FontFamily::Monospace] {
        let names = fonts.families.entry(family).or_default();
        for name in chain.iter().rev() {
            names.insert(0, name.clone());
        }
    }

    // 粗体族与常规族使用相同顺序，保证字重切换不改变字形选区
    let bold_names = fonts
        .families
        .entry(FontFamily::Name(BOLD_FAMILY.into()))
        .or_default();
    for name in bold_chain.iter().rev() {
        bold_names.insert(0, name.clone());
    }

    ctx.set_fonts(fonts);
}
