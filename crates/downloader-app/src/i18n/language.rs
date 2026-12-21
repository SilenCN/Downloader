//! 支持的语言：语言枚举、系统区域检测与偏好解析。

use std::fmt;

/// 界面支持的语言
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Language {
    ZhHans,
    ZhHant,
    EnUs,
    EnGb,
    Ru,
    Ja,
    Ko,
    KoKp,
    Fr,
    Vi,
    Th,
    Id,
    Ms,
    Fil,
    My,
    Km,
    Lo,
}

impl Language {
    /// 设置面板与语言列表中的展示顺序
    pub const ALL: [Language; 17] = [
        Language::ZhHans,
        Language::ZhHant,
        Language::EnUs,
        Language::EnGb,
        Language::Ru,
        Language::Ja,
        Language::Ko,
        Language::KoKp,
        Language::Fr,
        Language::Vi,
        Language::Th,
        Language::Id,
        Language::Ms,
        Language::Fil,
        Language::My,
        Language::Km,
        Language::Lo,
    ];

    /// 持久化用的 BCP 47 风格语言代码
    pub fn code(self) -> &'static str {
        match self {
            Language::ZhHans => "zh-Hans",
            Language::ZhHant => "zh-Hant",
            Language::EnUs => "en-US",
            Language::EnGb => "en-GB",
            Language::Ru => "ru",
            Language::Ja => "ja",
            Language::Ko => "ko",
            Language::KoKp => "ko-KP",
            Language::Fr => "fr",
            Language::Vi => "vi",
            Language::Th => "th",
            Language::Id => "id",
            Language::Ms => "ms",
            Language::Fil => "fil",
            Language::My => "my",
            Language::Km => "km",
            Language::Lo => "lo",
        }
    }

    /// 用该语言自身文字书写的名称（语言选择器显示）
    pub fn native_name(self) -> &'static str {
        match self {
            Language::ZhHans => "简体中文",
            Language::ZhHant => "繁體中文",
            Language::EnUs => "English (US)",
            Language::EnGb => "English (UK)",
            Language::Ru => "Русский",
            Language::Ja => "日本語",
            Language::Ko => "한국어",
            Language::KoKp => "조선말",
            Language::Fr => "Français",
            Language::Vi => "Tiếng Việt",
            Language::Th => "ไทย",
            Language::Id => "Bahasa Indonesia",
            Language::Ms => "Bahasa Melayu",
            Language::Fil => "Filipino",
            Language::My => "မြန်မာ",
            Language::Km => "ខ្មែរ",
            Language::Lo => "ລາວ",
        }
    }

    /// 按语言代码（或旧设置中的区域代码）解析，找不到返回 None
    pub fn from_code(code: &str) -> Option<Self> {
        let norm = code.trim().replace('_', "-").to_ascii_lowercase();
        let parts: Vec<&str> = norm.split('-').filter(|p| !p.is_empty()).collect();
        let lang = *parts.first()?;
        // 组合标签优先精确匹配
        match lang {
            "zh" => {
                let region = parts.get(1).copied().unwrap_or("");
                let script = parts.get(1).copied().unwrap_or("");
                if matches!(region, "hant" | "tw" | "hk" | "mo")
                    || matches!(script, "hant")
                    || parts.get(2) == Some(&"hant")
                {
                    Some(Language::ZhHant)
                } else {
                    Some(Language::ZhHans)
                }
            }
            "en" => {
                let region = parts.get(1).copied().unwrap_or("");
                if matches!(region, "gb" | "uk" | "au" | "nz" | "ie" | "in" | "za") {
                    Some(Language::EnGb)
                } else {
                    Some(Language::EnUs)
                }
            }
            "ko" => {
                if matches!(parts.get(1).copied(), Some("kp")) {
                    Some(Language::KoKp)
                } else {
                    Some(Language::Ko)
                }
            }
            "ru" => Some(Language::Ru),
            "ja" => Some(Language::Ja),
            "fr" => Some(Language::Fr),
            "vi" => Some(Language::Vi),
            "th" => Some(Language::Th),
            "id" | "in" => Some(Language::Id),
            "ms" => Some(Language::Ms),
            "fil" | "tl" => Some(Language::Fil),
            "my" => Some(Language::My),
            "km" => Some(Language::Km),
            "lo" => Some(Language::Lo),
            _ => None,
        }
    }

    /// 解析设置中的语言：空值表示跟随系统
    pub fn resolve(saved: &str) -> Self {
        if saved.trim().is_empty() {
            return Self::detect_system();
        }
        Self::from_code(saved).unwrap_or_else(Self::detect_system)
    }

    /// 按环境变量（LC_ALL → LC_MESSAGES → LANG → LANGUAGE）检测系统语言
    pub fn detect_system() -> Self {
        let mut candidates: Vec<String> = Vec::new();
        for var in ["LC_ALL", "LC_MESSAGES", "LANG"] {
            if let Ok(v) = std::env::var(var) {
                if !v.trim().is_empty() {
                    candidates.push(v);
                    break;
                }
            }
        }
        if let Ok(list) = std::env::var("LANGUAGE") {
            candidates.extend(list.split(':').map(|s| s.to_string()));
        }
        for cand in candidates {
            let cleaned = cand
                .split('.')
                .next()
                .unwrap_or("")
                .split('@')
                .next()
                .unwrap_or("");
            if cleaned.eq_ignore_ascii_case("c") || cleaned.eq_ignore_ascii_case("posix") {
                continue;
            }
            if let Some(lang) = Self::from_code(cleaned) {
                return lang;
            }
        }
        Language::ZhHans
    }
}

impl fmt::Display for Language {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_codes_with_regions_and_scripts() {
        assert_eq!(Language::from_code("zh_CN.UTF-8"), Some(Language::ZhHans));
        assert_eq!(Language::from_code("zh_TW"), Some(Language::ZhHant));
        assert_eq!(Language::from_code("zh-Hant-HK"), Some(Language::ZhHant));
        assert_eq!(Language::from_code("en_US"), Some(Language::EnUs));
        assert_eq!(Language::from_code("en_GB"), Some(Language::EnGb));
        assert_eq!(Language::from_code("ko-KP"), Some(Language::KoKp));
        assert_eq!(Language::from_code("fil_PH"), Some(Language::Fil));
        assert_eq!(Language::from_code("tl"), Some(Language::Fil));
        assert_eq!(Language::from_code("vi_VN"), Some(Language::Vi));
        assert_eq!(Language::from_code("xx"), None);
    }

    #[test]
    fn every_language_round_trips_code() {
        for lang in Language::ALL {
            assert_eq!(Language::from_code(lang.code()), Some(lang));
            assert!(!lang.native_name().is_empty());
        }
    }
}
