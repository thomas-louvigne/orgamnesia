#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Lang {
    #[default]
    Fr,
    En,
    De,
    Es,
}

impl Lang {
    pub fn from_code(s: &str) -> Self {
        match s {
            "en" => Self::En,
            "de" => Self::De,
            "es" => Self::Es,
            _ => Self::Fr,
        }
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Fr => "fr",
            Self::De => "de",
            Self::Es => "es",
        }
    }
    /// The locale of the dates, for `toLocaleString`.
    pub fn locale(self) -> &'static str {
        match self {
            Self::En => "en-GB",
            Self::Fr => "fr-FR",
            Self::De => "de-DE",
            Self::Es => "es-ES",
        }
    }
}

thread_local! {
    /// The language of the interface, for what is worded outside the components
    /// (the backend's errors, the crash message). Kept by `App`.
    static CURRENT: std::cell::Cell<Lang> = std::cell::Cell::new(Lang::default());
}

pub fn set_current(lang: Lang) {
    CURRENT.with(|c| c.set(lang));
}

pub fn current() -> Lang {
    CURRENT.with(|c| c.get())
}

mod panels;
mod settings;
mod editing;
mod git;
mod dialogs;
mod status;
mod s3;

/// The text of `key` in `lang`; the key itself when it has none. German and
/// Spanish are in `de.tsv` and `es.tsv` (`key<TAB>text`), English when missing.
pub fn t(key: &'static str, lang: Lang) -> &'static str {
    if let Some(text) = table(lang).and_then(|table| table.get(key)) { return text; }
    let lang = if matches!(lang, Lang::De | Lang::Es) { Lang::En } else { lang };
    [panels::t, settings::t, editing::t, git::t, dialogs::t, status::t, s3::t]
        .iter().find_map(|t| t(key, lang)).unwrap_or(key)
}

type Table = std::collections::HashMap<&'static str, &'static str>;

/// The texts of a language kept in a `.tsv` file, `\n` standing for a new line.
fn table(lang: Lang) -> Option<&'static Table> {
    static DE: std::sync::OnceLock<Table> = std::sync::OnceLock::new();
    static ES: std::sync::OnceLock<Table> = std::sync::OnceLock::new();
    let (cell, text) = match lang {
        Lang::De => (&DE, include_str!("i18n/de.tsv")),
        Lang::Es => (&ES, include_str!("i18n/es.tsv")),
        _ => return None,
    };
    Some(cell.get_or_init(|| text.lines().filter_map(|l| l.split_once('\t')).map(|(k, v)| {
        let v: &'static str = if v.contains("\\n") { Box::leak(v.replace("\\n", "\n").into_boxed_str()) } else { v };
        (k, v)
    }).collect()))
}

#[cfg(test)]
mod tests;
