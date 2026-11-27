use crate::prelude::*;
use bevy::prelude::*;
use std::iter;
use std::path::PathBuf;
use yarnspinner::core::Language;

/// The localizations used by a [`YarnProject`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Localizations {
    /// The language the Yarn files themselves are written in.
    pub base_localization: Localization,
    /// The supported translations of the Yarn files. Will be loaded from somewhere by the [`TextProvider`].
    /// See [`StringsFileTextProvider`](crate::default_impl::StringsFileTextProvider) for how this is done by default.
    pub translations: Vec<Localization>,
}

impl Localizations {
    /// Returns whether the given language is supported by these [`Localizations`] as either a base language or a translation.
    pub fn supports_language(&self, language: &Language) -> bool {
        self.supported_languages()
            .any(|supported_language| supported_language == language)
    }

    /// Returns the localization for the given translation, if it exists. Will return [`None`] if the given language is not supported or the base language.
    pub(crate) fn translation(&self, language: &Language) -> Option<&Localization> {
        self.translations
            .iter()
            .find(|localization| localization.language == *language)
    }

    pub(crate) fn supported_localization(&self, language: &Language) -> Option<&Localization> {
        iter::once(&self.base_localization)
            .chain(self.translations.iter())
            .find(|localization| localization.language == *language)
    }

    /// Iterates over all supported languages, including the base language.
    pub fn supported_languages(&self) -> impl Iterator<Item = &Language> {
        iter::once(&self.base_localization.language).chain(
            self.translations
                .iter()
                .map(|localization| &localization.language),
        )
    }
}

/// A supported localization inside [`Localizations`]. Read from the `.yarnproject` file.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Localization {
    /// The language of this localization.
    pub language: Language,
    /// The asset path of the strings file for this localization, taken from the `strings` entry of
    /// the `.yarnproject`'s `localisation` section and resolved relative to the `.yarnproject` file.
    /// There is no default. Always [`None`] for the base localization, whose lines come from the
    /// compiled project. Switching the [`StringsFileTextProvider`](crate::default_impl::StringsFileTextProvider)
    /// to a translation without one panics.
    pub strings_file: Option<PathBuf>,
    /// The asset path of the folder containing the line assets for this localization, taken from the
    /// `assets` entry of the `.yarnproject`'s `localisation` section and resolved relative to the
    /// `.yarnproject` file. There is no default. If [`None`], asset providers find no assets for this language.
    pub assets_sub_folder: Option<PathBuf>,
}
