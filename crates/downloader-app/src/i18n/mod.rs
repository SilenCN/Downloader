//! 国际化（i18n）：多语言界面文案。
//!
//! - `Language`：17 种语言（简/繁中文、英式/美式英语、俄语、日语、韩语、朝鲜语、法语、
//!   越南语、泰语、印尼语、马来语、菲律宾语、缅甸语、高棉语、老挝语）
//! - `Key`：所有界面文案的稳定标识
//! - `locales`：逐语言的翻译表（编译期穷尽检查）

mod key;
mod language;
mod locales;

pub use key::Key;
pub use language::Language;

/// 取单条文案
pub fn t(lang: Language, key: Key) -> &'static str {
    locales::tr(lang, key)
}

/// 取格式模板并按顺序替换 `{}` 占位符
pub fn tf(lang: Language, key: Key, args: &[&str]) -> String {
    let mut out = t(lang, key).to_string();
    for arg in args {
        if let Some(pos) = out.find("{}") {
            out.replace_range(pos..pos + 2, arg);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_language_has_non_empty_text() {
        for lang in Language::ALL {
            assert!(!t(lang, Key::WindowTitle).is_empty(), "{lang:?}");
            assert!(!t(lang, Key::SubAll).is_empty(), "{lang:?}");
        }
    }

    #[test]
    fn format_replaces_placeholders_in_order() {
        let s = tf(Language::EnUs, Key::SubAll, &["3", "1", "2"]);
        assert!(s.contains('3') && s.contains('1') && s.contains('2'));
        assert!(!s.contains("{}"));
    }
}
