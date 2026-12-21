//! 翻译表分发：每个语言一个独立模块，编译期保证穷尽所有 `Key`。

use super::{Key, Language};

mod en_gb;
mod en_us;
mod fil;
mod fr;
mod id;
mod ja;
mod km;
mod ko;
mod ko_kp;
mod lo;
mod ms;
mod my;
mod ru;
mod th;
mod vi;
mod zh_hans;
mod zh_hant;

/// 查询某语言下某键的文案
pub(super) fn tr(lang: Language, key: Key) -> &'static str {
    match lang {
        Language::ZhHans => zh_hans::tr(key),
        Language::ZhHant => zh_hant::tr(key),
        Language::EnUs => en_us::tr(key),
        Language::EnGb => en_gb::tr(key),
        Language::Ru => ru::tr(key),
        Language::Ja => ja::tr(key),
        Language::Ko => ko::tr(key),
        Language::KoKp => ko_kp::tr(key),
        Language::Fr => fr::tr(key),
        Language::Vi => vi::tr(key),
        Language::Th => th::tr(key),
        Language::Id => id::tr(key),
        Language::Ms => ms::tr(key),
        Language::Fil => fil::tr(key),
        Language::My => my::tr(key),
        Language::Km => km::tr(key),
        Language::Lo => lo::tr(key),
    }
}
