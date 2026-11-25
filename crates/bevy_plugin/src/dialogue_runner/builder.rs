use crate::default_impl::{MemoryVariableStorage, StringsFileTextProvider};
use crate::dialogue_runner::runtime_interaction::DialogueExecutionSystemSet;
use crate::fmt_utils::SkipDebug;
use crate::line_provider::SharedTextProvider;
use crate::prelude::*;
use bevy::asset::io::embedded::GetAssetServer;
use bevy::platform::collections::{HashMap, HashSet};
use bevy::prelude::*;
use std::any::{Any, TypeId};
use std::fmt::Debug;

pub(crate) fn plugin(app: &mut App) {
    if app.get_asset_server().watching_for_changes() {
        app.add_systems(
            Update,
            hot_reload_runners
                .before(DialogueExecutionSystemSet)
                .in_set(YarnSpinnerSystemSet),
        );
    }
}

/// Updates [`DialogueRunner`]s in place when their [`YarnProject`] reloads.
fn hot_reload_runners(
    mut messages: MessageReader<AssetEvent<YarnProject>>,
    projects: Res<Assets<YarnProject>>,
    mut runners: Query<&mut DialogueRunner>,
) {
    let modified: HashSet<_> = messages
        .read()
        .filter_map(|msg| match msg {
            AssetEvent::Modified { id } => Some(*id),
            _ => None,
        })
        .collect();
    if modified.is_empty() {
        return;
    }
    for mut runner in &mut runners {
        let id = runner.yarn_project.id();
        if !modified.contains(&id) {
            continue;
        }
        let Some(project) = projects.get(id) else {
            continue;
        };
        runner.reload_from_project(project);
    }
}

/// A builder for [`DialogueRunner`]. Get one from [`DialogueRunners::builder`] or
/// configure one inline with [`DialogueRunners::spawn_with`].
#[derive(Debug)]
pub struct DialogueRunnerBuilder {
    variable_storage: Box<dyn VariableStorage>,
    text_provider: SharedTextProvider,
    asset_providers: HashMap<TypeId, Box<dyn AssetProvider>>,
    library: YarnLibrary,
    commands: YarnCommands,
    asset_server: SkipDebug<AssetServer>,
    program: YarnProgram,
    localizations: Localizations,
    handle: Handle<YarnProject>,
}

impl DialogueRunnerBuilder {
    #[must_use]
    pub(crate) fn from_yarn_project(
        commands: &mut Commands,
        asset_server: AssetServer,
        yarn_project: &YarnProject,
        handle: Handle<YarnProject>,
    ) -> Self {
        Self {
            variable_storage: Box::new(MemoryVariableStorage::new()),
            text_provider: SharedTextProvider::new(StringsFileTextProvider::from_yarn_project(
                asset_server.clone(),
                yarn_project,
            )),
            asset_providers: HashMap::default(),
            library: YarnLibrary::standard_library(),
            commands: YarnCommands::builtin_commands(commands),
            asset_server: SkipDebug(asset_server),
            program: yarn_project.program().clone(),
            localizations: yarn_project.localizations(),
            handle,
        }
    }

    /// Replaces the [`VariableStorage`] used by the [`DialogueRunner`]. By default, this is a [`MemoryVariableStorage`].
    #[must_use]
    pub fn with_variable_storage(mut self, storage: Box<dyn VariableStorage>) -> Self {
        self.variable_storage = storage;
        self
    }

    /// Replaces the [`TextProvider`] used by the [`DialogueRunner`]. By default, this is a [`StringsFileTextProvider`].
    #[must_use]
    pub fn with_text_provider(mut self, provider: impl TextProvider + 'static) -> Self {
        self.text_provider.replace(provider);
        self
    }

    /// Adds an [`AssetProvider`] to the [`DialogueRunner`]. By default, none are registered.
    #[must_use]
    pub fn add_asset_provider(mut self, provider: impl AssetProvider + 'static) -> Self {
        self.asset_providers
            .insert(provider.type_id(), Box::new(provider));
        self
    }

    /// Builds the [`DialogueRunner`]. See [`DialogueRunnerBuilder::try_build`] for the fallible version.
    pub fn build(self) -> DialogueRunner {
        self.try_build().unwrap_or_else(|error| {
            panic!("Failed to build DialogueRunner: {error}");
        })
    }

    /// Builds the [`DialogueRunner`].
    pub fn try_build(mut self) -> Result<DialogueRunner> {
        let text_provider = Box::new(self.text_provider);

        let mut dialogue = Dialogue::new(self.variable_storage, text_provider.clone());
        dialogue
            .set_line_hints_enabled(true)
            .library_mut()
            .extend(self.library);
        dialogue.add_program(self.program);

        let localizations = self.localizations;
        for asset_provider in self.asset_providers.values_mut() {
            asset_provider.set_localizations(localizations.clone());
            asset_provider.set_asset_server(self.asset_server.0.clone());
        }

        let popped_line_hints = dialogue.pop_line_hints();
        let mut dialogue_runner = DialogueRunner {
            dialogue: Some(dialogue),
            text_provider,
            popped_line_hints,
            run_selected_options_as_lines: false,
            asset_providers: self.asset_providers,
            commands: self.commands,
            is_running: default(),
            command_tasks: default(),
            will_continue_in_next_update: default(),
            last_selected_option: default(),
            just_started: default(),
            unsent_events: default(),
            localizations: localizations.clone(),
            yarn_project: self.handle,
        };
        dialogue_runner.set_language(localizations.base_localization.language);

        Ok(dialogue_runner)
    }
}
