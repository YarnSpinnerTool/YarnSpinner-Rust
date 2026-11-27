use crate::UnderlyingTextProvider;
use crate::fmt_utils::SkipDebug;
use crate::line_provider::TextProvider;
use crate::prelude::*;

use bevy::ecs::message::MessageCursor;
use bevy::prelude::*;
use std::any::Any;
use std::collections::HashMap;
use std::sync::{Arc, RwLock};
use yarnspinner::core::{Language, StringsFile};

pub(crate) fn strings_file_text_provider_plugin(_app: &mut App) {}

/// The default [`TextProvider`] used by a [`DialogueRunner`] unless overridden with [`DialogueRunnerBuilder::with_text_provider`].
/// If the [`DialogueRunner`]'s language is the base language, i.e. the one the Yarn files are written in,
/// this will send the lines as they appear in the Yarn file. If [`DialogueRunner::set_language`] or [`DialogueRunner::set_text_language`] were used to
/// set the language to a language supported by a translation in the [`Localizations`], this loads the strings file for that translation through the
/// [`AssetServer`] from the path set in the `.yarnproject`. Lines missing from the strings file fall back to the base language.
/// Until the strings file has loaded, the dialogue does not advance, so if it never loads, the dialogue waits indefinitely.
#[derive(Debug, Clone)]
pub struct StringsFileTextProvider {
    asset_server: SkipDebug<AssetServer>,
    localizations: Localizations,
    language: Option<Language>,
    base_string_table: HashMap<LineId, String>,
    strings_file_handle: Option<Handle<StringsFile>>,
    translation_string_table: Option<HashMap<LineId, String>>,
    event_cursor: Arc<RwLock<MessageCursor<AssetEvent<StringsFile>>>>,
}

impl UnderlyingTextProvider for StringsFileTextProvider {
    fn clone_shallow(&self) -> Box<dyn UnderlyingTextProvider> {
        Box::new(self.clone())
    }

    fn accept_line_hints(&mut self, _line_ids: &[LineId]) {
        // no-op
    }

    fn get_text(&self, id: &LineId) -> Option<String> {
        if self.is_base_language() {
            return self.base_string_table.get(id).cloned();
        }

        self.translation_string_table
            .as_ref()
            .and_then(|table| table.get(id).cloned())
            .or_else(|| {
                let language = self.language.as_ref().unwrap();
                if self.translation_string_table.is_some() {
                    warn!("Did not find translation for line {id} in language {language} because it is untranslated, falling back to base language.");
                } else {
                    warn!("Did not find translation for line {id} in language {language} because the strings file has not been loaded yet, falling back to base language.");
                }
                self.base_string_table.get(id).cloned()
            })
    }

    fn set_language(&mut self, language: Option<Language>) {
        if language == self.language {
            return;
        }

        self.set_language_invalidating_translation(language.clone());
        if self.is_base_language() {
            return;
        }
        let language = language.unwrap();

        let localizations = self.localizations.clone();
        if language == localizations.base_localization.language {
            self.set_language_invalidating_translation(None);
            return;
        }
        let Some(localization) = localizations.translation(&language) else {
            let languages = localizations
                .supported_languages()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(", ");
            panic!(
                "Set language to {language}, but that language is not supported. Expected one of {languages}."
            );
        };
        let path = localization
            .strings_file
            .as_ref()
            .expect("strings file path must be set")
            .as_path();
        let asset_path = path.to_string_lossy().replace('\\', "/");
        self.strings_file_handle
            .replace(self.asset_server.load(asset_path));
    }

    fn get_language(&self) -> Option<Language> {
        self.language.clone()
    }

    fn are_lines_available(&self) -> bool {
        let is_base_language = self.is_base_language();
        let has_fetched_translation = || self.translation_string_table.is_some();
        is_base_language || has_fetched_translation()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl StringsFileTextProvider {
    /// Create a new text provider from a Yarn project. This is done for you when building a runner through [`DialogueRunners`].
    pub fn from_yarn_project(asset_server: AssetServer, yarn_project: &YarnProject) -> Self {
        Self {
            localizations: yarn_project.localizations().clone(),
            language: None,
            base_string_table: yarn_project
                .texts()
                .map(|(k, v)| (k.to_owned(), v.to_owned()))
                .collect(),
            strings_file_handle: None,
            translation_string_table: None,
            event_cursor: Default::default(),
            asset_server: SkipDebug(asset_server),
        }
    }
    fn set_language_invalidating_translation(&mut self, language: impl Into<Option<Language>>) {
        self.language = language.into();
        self.translation_string_table = None;
        self.strings_file_handle = None;
    }

    fn is_base_language(&self) -> bool {
        self.language.is_none()
            || self
                .language
                .as_ref()
                .map(|l| *l == self.localizations.base_localization.language)
                .unwrap_or_default()
    }
}

impl TextProvider for StringsFileTextProvider {
    fn set_base_string_table(&mut self, string_table: HashMap<LineId, String>) {
        self.base_string_table = string_table;
    }

    fn extend_base_string_table(&mut self, string_table: HashMap<LineId, String>) {
        self.base_string_table.extend(string_table);
    }

    fn on_project_reloaded(&mut self, project: &YarnProject) {
        self.base_string_table = project
            .texts()
            .map(|(id, text)| (id.clone(), text.to_owned()))
            .collect();
        self.localizations = project.localizations();

        if self.is_base_language() {
            return;
        }
        let language = self.language.clone().unwrap();
        let Some(localization) = self.localizations.translation(&language) else {
            warn!(
                "Language {language} is no longer supported after reloading the yarn project, falling back to the base language."
            );
            self.set_language_invalidating_translation(None);
            return;
        };

        // Only re-request the strings file if its path changed, so the current
        // translation stays available in the meantime. Changes to the file's
        // contents are picked up by `fetch_assets` on their own.
        let old_path = self
            .strings_file_handle
            .as_ref()
            .and_then(|handle| self.asset_server.get_path(handle))
            .map(|path| path.path().to_path_buf());
        if old_path != localization.strings_file {
            self.set_language_invalidating_translation(None);
            self.set_language(Some(language));
        }
    }

    fn take_fetched_assets(&mut self, asset: Box<dyn Any>) {
        let string_table: Box<HashMap<LineId, String>> = asset.downcast().unwrap();
        self.translation_string_table.replace(*string_table);
    }

    fn fetch_assets(&self, world: &World) -> Option<Box<dyn Any + 'static>> {
        if self.is_base_language() {
            return None;
        }
        let handle = self.strings_file_handle.as_ref()?;
        if !self.asset_server.is_loaded_with_dependencies(handle) {
            return None;
        }
        let asset_events = world.resource::<Messages<AssetEvent<StringsFile>>>();
        let strings_file_has_changed = || {
            let mut cursor = self.event_cursor.write().unwrap();
            cursor.read(asset_events).any(|event| match event {
                AssetEvent::Modified { id } => *id == handle.id(),
                _ => false,
            })
        };
        let has_no_translation_yet = self.translation_string_table.is_none();
        if has_no_translation_yet || strings_file_has_changed() {
            let strings_file = world.resource::<Assets<StringsFile>>().get(handle).unwrap();
            let expected_language = self.language.as_ref().unwrap();
            if let Some((_, record)) = &strings_file
                .iter()
                .find(|(_, record)| &record.language != expected_language)
            {
                let path = self.asset_server.get_path(handle).unwrap();
                panic!(
                    "Expected strings file at {path} to only contain language {expected_language}, but its entry with id \"{id}\" is for language {actual_language}.",
                    path = path.path().display(),
                    id = record.id,
                    actual_language = record.language,
                );
            }
            let string_table: HashMap<LineId, String> = strings_file
                .iter()
                .map(|(id, record)| (id.clone(), record.text.clone()))
                .collect();
            Some(Box::new(string_table))
        } else {
            None
        }
    }
}
