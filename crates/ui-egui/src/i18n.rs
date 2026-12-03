//! Internationalization (English `en` & Simplified Chinese `zh`) powered by
//! ArtCraft's official `craft-i18n` crate and embedded TSV catalogs.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU8, Ordering};

use craft_i18n::{Embedded, I18n, Lang};

static EMBEDDED: &Embedded = &[("zh", "", include_str!("../i18n/zh.tsv"))];
static CATALOG: OnceLock<I18n> = OnceLock::new();
static ACTIVE_PREF: AtomicU8 = AtomicU8::new(0);

/// User-selected interface language preference persisted in `config.json`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LanguagePref {
    /// Follow the operating system's preferred locale (`zh` on Chinese OS, else `en`).
    #[default]
    System,
    /// Force English (`en`).
    En,
    /// Force Simplified Chinese (`zh`).
    Zh,
}

impl LanguagePref {
    /// Persisted lowercase code (`"system"`, `"en"`, `"zh"`).
    #[must_use]
    pub const fn as_code(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::En => "en",
            Self::Zh => "zh",
        }
    }

    /// Parses a persisted language preference string (defaults to [`Self::System`]).
    #[must_use]
    pub fn from_code(code: &str) -> Self {
        match code.trim().to_ascii_lowercase().as_str() {
            "en" | "en-us" | "en-gb" | "english" => Self::En,
            "zh" | "zh-cn" | "zh-hans" | "chinese" => Self::Zh,
            _ => Self::System,
        }
    }

    const fn to_u8(self) -> u8 {
        match self {
            Self::System => 0,
            Self::En => 1,
            Self::Zh => 2,
        }
    }

    const fn from_u8(raw: u8) -> Self {
        match raw {
            1 => Self::En,
            2 => Self::Zh,
            _ => Self::System,
        }
    }
}

/// Returns the lazily-initialized global `craft_i18n::I18n` catalog supporting `en` and `zh`.
#[must_use]
pub fn catalog() -> &'static I18n {
    CATALOG.get_or_init(|| {
        let (i18n, _problems) = I18n::new(EMBEDDED, &["zh"]);
        i18n
    })
}

/// Updates the active UI language preference immediately (takes effect on the next frame).
pub fn set_language_pref(pref: LanguagePref) {
    ACTIVE_PREF.store(pref.to_u8(), Ordering::Relaxed);
}

/// Returns the currently selected [`LanguagePref`].
#[must_use]
pub fn language_pref() -> LanguagePref {
    LanguagePref::from_u8(ACTIVE_PREF.load(Ordering::Relaxed))
}

/// Resolves the active [`craft_i18n::Lang`] (`Lang::EN` or `zh`) from [`language_pref`].
#[must_use]
pub fn active_lang() -> Lang {
    let i18n = catalog();
    match language_pref() {
        LanguagePref::System => i18n.system_lang(),
        LanguagePref::En => Lang::EN,
        LanguagePref::Zh => i18n.from_code("zh").unwrap_or(Lang::EN),
    }
}

/// Returns the active BCP-47 language code (`"en"` or `"zh"`).
#[must_use]
pub fn active_code() -> &'static str {
    catalog().code(active_lang())
}

/// Translates a static English UI string into the active language with zero allocation.
#[must_use]
pub fn tr(source: &'static str) -> &'static str {
    catalog().t(active_lang(), source)
}

/// Translates a borrowed English UI string into the active language.
#[must_use]
pub fn tr_str(source: &str) -> &str {
    catalog().t(active_lang(), source)
}

/// Translates an English template string and fills `{name}` placeholders via `craft_i18n::fmt`.
#[must_use]
pub fn tr_fmt(source: &str, args: &[(&str, &str)]) -> String {
    let template = catalog().t(active_lang(), source);
    craft_i18n::fmt(template, args)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zh_catalog_loads_with_zero_parse_problems() {
        let (rows, row_problems) = craft_i18n::catalog::parse(include_str!("../i18n/zh.tsv"), 1);
        assert!(row_problems.is_empty(), "zh.tsv row problems: {row_problems:?}");
        assert!(!rows.is_empty());
        let (i18n, problems) = I18n::new(EMBEDDED, &["zh"]);
        assert!(problems.is_empty(), "zh.tsv problems: {problems:?}");
        let zh = i18n.from_code("zh").unwrap_or(Lang::EN);
        assert_eq!(i18n.t(zh, "Changes"), "更改");
        assert_eq!(i18n.t(zh, "History"), "历史");
        assert_eq!(i18n.t(zh, "Filter files..."), "筛选文件...");
        assert_eq!(i18n.t(zh, "Repository"), "仓库");
        assert_eq!(i18n.t(zh, "Settings"), "设置");
    }

    #[test]
    fn language_pref_roundtrips_codes() {
        assert_eq!(LanguagePref::from_code("system"), LanguagePref::System);
        assert_eq!(LanguagePref::from_code("zh-CN"), LanguagePref::Zh);
        assert_eq!(LanguagePref::from_code("en-US"), LanguagePref::En);
        assert_eq!(LanguagePref::Zh.as_code(), "zh");
    }
}
