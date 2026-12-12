//! The alphabetical order of titles and names.

use icu_collator::options::{CollatorOptions, Strength};
use icu_collator::{Collator, CollatorBorrowed};
use icu_locale_core::Locale;
use typst_library::foundations::{Scope, Str, func};

/// The order of a language: every letter where its readers look for it (`ç`
/// after `c` in Turkish, `ä` beside `a` in German and after `z` in Swedish).
/// Case does not count, accents do.
pub struct Collation(CollatorBorrowed<'static>);

impl Collation {
    /// The order of `lang`, a language code like in `site.toml` (`tr`,
    /// `en-US`); the one languages have in common if it is unknown.
    pub fn new(lang: &str) -> Self {
        let locale = Locale::try_from_str(lang).unwrap_or(Locale::UNKNOWN);
        let mut options = CollatorOptions::default();
        options.strength = Some(Strength::Secondary);
        let collator = Collator::try_new(locale.into(), options);
        Self(collator.expect("the rules of every language are built in"))
    }

    /// What to sort by instead of `text`: compared as they are, two keys are
    /// in the order of their texts.
    pub fn key(&self, text: &str) -> String {
        let mut key = Vec::new();
        let Ok(()) = self.0.write_sort_key_to(text, &mut key);
        // A character per byte: they compare like the bytes.
        key.into_iter().map(char::from).collect()
    }
}

/// [`Collation::key`] for `lib.typ`, which sorts pages too.
#[func(name = "typeset-sort-key", title = "Sort Key")]
fn sort_key(
    /// The text to sort.
    text: Str,
    /// The language whose order it is.
    lang: Str,
) -> Str {
    Collation::new(&lang).key(&text).into()
}

/// Gives `lib.typ` the functions it cannot have from Typst.
pub(crate) fn define(scope: &mut Scope) {
    scope.define_func::<sort_key>();
}

#[cfg(test)]
mod tests {
    use super::Collation;

    fn sorted<'a>(lang: &str, texts: &[&'a str]) -> Vec<&'a str> {
        let collation = Collation::new(lang);
        let mut texts = texts.to_vec();
        texts.sort_by_key(|text| collation.key(text));
        texts
    }

    #[test]
    fn letters_are_where_the_language_has_them() {
        let alphabet = [
            "a", "b", "c", "ç", "d", "e", "f", "g", "ğ", "h", "ı", "i", "j", "k", "l", "m", "n",
            "o", "ö", "p", "r", "s", "ş", "t", "u", "ü", "v", "y", "z",
        ];
        let mut mixed = alphabet;
        mixed.reverse();
        assert_eq!(sorted("tr", &mixed), alphabet);
        assert_eq!(sorted("de", &["z", "ä", "b", "a"]), ["a", "ä", "b", "z"]);
        assert_eq!(sorted("sv", &["ä", "z", "å", "a"]), ["a", "z", "å", "ä"]);
        // Two letters can be one: `ch` comes after `h` in Czech.
        assert_eq!(
            sorted("cs", &["chata", "hora", "cena"]),
            ["cena", "hora", "chata"]
        );
    }

    #[test]
    fn case_does_not_count_and_accents_do() {
        let key = |lang: &str, text: &str| Collation::new(lang).key(text);
        assert_eq!(key("tr", "IŞIK İPLİK"), key("tr", "ışık iplik"));
        assert_eq!(key("en", "Beta"), key("en", "bETA"));
        assert!(key("en", "résumé") > key("en", "resume"));
        assert!(key("en", "résumé") < key("en", "resumes"));
    }

    #[test]
    fn unknown_languages_have_the_common_order() {
        for lang in ["qqq", "x", ""] {
            assert_eq!(sorted(lang, &["z", "é", "f", "e"]), ["e", "é", "f", "z"]);
        }
    }
}
