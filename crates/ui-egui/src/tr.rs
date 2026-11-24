//! Interface text through the shared `craft-i18n` catalogs, English as the key.
//!
//! RePixel has no catalog in storytold/craft-i18n yet (`locales/<code>/repixel.tsv`), so only English is
//! offered and every lookup returns its key. When the catalog lands, the build script embeds it from
//! `CRAFT_I18N_DIR` at the commit in `craft-i18n.rev` and this constructor takes the embedded table; call sites
//! do not change.

use craft::i18n::{I18n, Lang};
use std::sync::Arc;

/// The interface's translator. Cheap to clone.
#[derive(Clone)]
pub struct Tr {
    i18n: Arc<I18n>,
    lang: Lang,
}

impl Tr {
    /// English only, until the RePixel catalog exists upstream.
    pub fn english() -> Self {
        let (i18n, _problems) = I18n::from_owned(Vec::new(), &[]);
        Tr { i18n: Arc::new(i18n), lang: Lang::EN }
    }

    /// `source` in the interface language.
    pub fn t(&self, source: &str) -> String {
        self.i18n.t(self.lang, source).to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn english_returns_the_key() {
        assert_eq!(Tr::english().t("Open Image…"), "Open Image…");
    }
}
