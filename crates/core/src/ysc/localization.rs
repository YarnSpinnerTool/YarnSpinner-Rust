use core::fmt::Display;

use crate::prelude::*;
use icu_locale_core::{LanguageIdentifier, Locale};

/// IETF BCP 47 code.
/// The default is "en-US".
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "bevy",
    derive(Reflect),
    reflect(opaque, Debug, PartialEq, Hash, Clone)
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Language(pub(crate) LanguageIdentifier);
impl Language {
    /// Creates a new `Language` from a string. Panics if the string is not a valid IETF BCP 47 code.
    pub fn new(language: impl Into<String>) -> Self {
        let language = language.into();
        Self(language.parse().unwrap())
    }
    /// Gets the inner [`LanguageIdentifier`]
    pub fn id(&self) -> &LanguageIdentifier {
        &self.0
    }
    /// Gets the locale, consuming self.
    pub fn to_locale(self) -> Locale {
        self.0.into()
    }
}

impl Display for Language {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        self.0.fmt(f)
    }
}

impl Default for Language {
    fn default() -> Self {
        "en-US".into()
    }
}

impl<T> From<T> for Language
where
    String: From<T>,
{
    fn from(language: T) -> Self {
        let language: String = language.into();
        Self::new(language)
    }
}

/// A single row of data as contained in a [`StringsFile`]
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "bevy", derive(bevy::prelude::Reflect))]
pub struct StringsFileRecord {
    /// The language that the line is written in.
    pub language: Language,
    /// The line ID for this line. This value will be the same across all localizations.
    pub id: LineId,
    /// The text of this line, in the language specified by [`language`](StringsFileRecord::language).
    pub text: String,
    /// The name of the Yarn script in which this line was originally found.
    pub file: String,
    /// The name of the node in which this line was originally found.
    ///
    /// This node can be found in the file indicated by [`file`](StringsFileRecord::file).
    pub node: String,

    /// The 1-indexed line number in the file indicated by [`file`](StringsFileRecord::file) at
    /// which the original version of this line can be found.
    pub line_number: usize,
    /// See [`Lock`]
    pub lock: Lock,
    /// A comment used to describe this line to translators.
    pub comment: String,
}

/// A string used as part of a mechanism for checking if translated
/// versions of this string are out of date.
///
/// This field contains the first 8 characters of the SHA-256 hash of
/// the line's text as it appeared in the base localization CSV file.
///
/// When a new StringTableEntry is created in a localized CSV file for a
/// .Yarn file, the Lock value is copied over from the base CSV file,
/// and used for the translated entry.
///
/// Because the base localization CSV is regenerated every time the
/// .Yarn file is imported, the base localization Lock value will change
/// if a line's text changes. This means that if the base lock and
/// translated lock differ, the translated line is out of date, and
/// needs to be updated.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "bevy", derive(bevy::prelude::Reflect))]
pub struct Lock(String);

// TODO: This could be used throughout the crate.
#[cfg(feature = "bevy")]
type HashMap<K, V> = bevy::platform::collections::HashMap<K, V>;

#[cfg(not(feature = "bevy"))]
type HashMap<K, V> = hashbrown::HashMap<K, V>;

/// A translation file.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "bevy", derive(bevy::prelude::Reflect, bevy::prelude::Asset))]
pub struct StringsFile(HashMap<LineId, StringsFileRecord>);

impl StringsFile {
    /// Creates a new [`StringsFile`] with no translations.
    pub fn new_with_single_language(
        records: Vec<StringsFileRecord>,
    ) -> core::result::Result<Self, String> {
        if let Some(language) = records.first().map(|record| &record.language) {
            for record in records.iter().skip(1) {
                if record.language != *language {
                    let err_msg = format!(
                        "Loaded strings file with mixed languages records must have the same language. Expected \"{}\", got \"{}\" in record: {record:#?}",
                        language, record.language
                    );
                    return Err(err_msg);
                }
            }
        }
        let records = records
            .into_iter()
            .map(|record| (record.id.clone(), record))
            .collect::<HashMap<_, _>>();
        Ok(Self(records))
    }

    pub fn get_offending_language(
        &self,
        expected_language: &Language,
    ) -> Option<&StringsFileRecord> {
        self.0
            .values()
            .find(|record| &record.language != expected_language)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&LineId, &StringsFileRecord)> {
        self.0.iter()
    }
}
