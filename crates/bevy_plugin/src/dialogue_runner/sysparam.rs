use crate::prelude::*;
use bevy::asset::{AssetLoadError, RecursiveDependencyLoadState};
use bevy::ecs::system::{EntityCommands, SystemParam};
use bevy::prelude::*;
use std::sync::Arc;
use thiserror::Error;
use yarnspinner::core::Language;

/// Errors from [`DialogueRunners`] operations.
#[allow(missing_docs)]
#[derive(Debug, Error)]
pub enum DialogueRunnersError {
    #[error("entity {0} has no DialogueRunner")]
    NoRunner(Entity),
    #[error("yarn project {0} is not loaded")]
    ProjectNotLoaded(AssetId<YarnProject>),
    #[error("yarn project {id} failed to load: {error}")]
    ProjectLoadFailed {
        id: AssetId<YarnProject>,
        error: Arc<AssetLoadError>,
    },
    #[error("the DialogueRunner is not running{}", if let Self::NotRunning(Some(entity)) = self {format!("On entity {entity:?}")} else {"".to_string()})]
    NotRunning(Option<Entity>),
    #[error("the DialogueRunner is waiting for an option selection{}", if let Self::WaitingForOptionSelection(Some(entity)) = self {format!("On entity {entity:?}")} else {"".to_string()})]
    WaitingForOptionSelection(Option<Entity>),
    #[error("language {language} is not supported by the runner on entity {entity}")]
    UnsupportedLanguage { entity: Entity, language: Language },
    #[error(transparent)]
    Runtime(#[from] yarnspinner::runtime::DialogueError),
    #[error(transparent)]
    VariableStorage(#[from] VariableStorageError),
}

/// Result alias for [`DialogueRunners`] operations.
pub type DialogueRunnersResult<T, E = DialogueRunnersError> = std::result::Result<T, E>;

// local override
type Result<T> = DialogueRunnersResult<T>;

/// A convenient API to create, query, and control [`DialogueRunner`]s.
///
/// ```ignore
/// fn enter_chapter(mut runners: DialogueRunners, project: Res<CurrentProject>) -> Result {
///     runners.spawn_and_start(&project.0, "Chapter1")?.insert(Name::new("Narrator"));
///     Ok(())
/// }
///
/// fn on_interact(trigger: On<Interact>, mut runners: DialogueRunners) -> Result {
///     runners.start_node(trigger.entity, "Shop")?;
///     Ok(())
/// }
/// ```
#[derive(SystemParam)]
pub struct DialogueRunners<'w, 's> {
    commands: Commands<'w, 's>,
    asset_server: Res<'w, AssetServer>,
    projects: Res<'w, Assets<YarnProject>>,
    runners: Query<'w, 's, (Entity, &'static mut DialogueRunner)>,
}

impl std::fmt::Debug for DialogueRunners<'_, '_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DialogueRunners")
            .field(
                "runners",
                &self.runners.iter().map(|(e, _)| e).collect::<Vec<_>>(),
            )
            .finish_non_exhaustive()
    }
}

impl DialogueRunners<'_, '_> {
    /// Returns the project if it (and its compiled output) has finished loading.
    pub fn project(&self, handle: impl Into<AssetId<YarnProject>>) -> Option<&YarnProject> {
        self.projects.get(handle.into())
    }

    /// Is the underlying [`YarnProject`] loaded and ready to be run?
    ///
    /// Returns `Ok(false)` while the project (or anything it depends on) is still
    /// loading, and [`DialogueRunnersError::ProjectLoadFailed`] with the asset
    /// server's error if loading failed. A failed hot reload also reports the
    /// failure, even though the previous version is still in `Assets`.
    pub fn is_ready(&self, handle: impl Into<AssetId<YarnProject>>) -> Result<bool> {
        let id = handle.into();
        match self.asset_server.recursive_dependency_load_state(id) {
            RecursiveDependencyLoadState::Loaded => Ok(true),
            RecursiveDependencyLoadState::Loading => Ok(false),
            // Assets added directly with `Assets::add` never go through the
            // asset server, so they report `NotLoaded` while being usable.
            RecursiveDependencyLoadState::NotLoaded => Ok(self.projects.contains(id)),
            RecursiveDependencyLoadState::Failed(error) => {
                Err(DialogueRunnersError::ProjectLoadFailed { id, error })
            }
        }
    }

    /// Returns a builder for a runner bound to `project`, or `None` if it isn't loaded.
    pub fn builder(&mut self, project: &Handle<YarnProject>) -> Option<DialogueRunnerBuilder> {
        let yarn_project = self.projects.get(project)?;
        Some(DialogueRunnerBuilder::from_yarn_project(
            &mut self.commands,
            self.asset_server.clone(),
            yarn_project,
            project.clone(),
        ))
    }

    /// Builds a runner with default settings, without spawning it.
    pub fn create(&mut self, project: &Handle<YarnProject>) -> Option<DialogueRunner> {
        self.builder(project).map(DialogueRunnerBuilder::build)
    }

    /// Spawns a new entity with a default runner for `project`.
    pub fn spawn(&mut self, project: &Handle<YarnProject>) -> Option<EntityCommands<'_>> {
        let runner = self.create(project)?;
        Some(self.commands.spawn(runner))
    }

    /// Spawns a new entity with a runner configured by `configure`, e.g. to add
    /// asset providers or a custom variable storage.
    pub fn spawn_with(
        &mut self,
        project: &Handle<YarnProject>,
        configure: impl FnOnce(DialogueRunnerBuilder) -> DialogueRunnerBuilder,
    ) -> Option<EntityCommands<'_>> {
        let runner = configure(self.builder(project)?).build();
        Some(self.commands.spawn(runner))
    }

    /// Spawns a new entity with a default runner for `project` and immediately
    /// starts it at `node`.
    pub fn spawn_and_start(
        &mut self,
        project: &Handle<YarnProject>,
        node: impl AsRef<str>,
    ) -> Result<EntityCommands<'_>> {
        if !self.is_ready(project)? {
            return Err(DialogueRunnersError::ProjectNotLoaded(project.id()));
        }
        let mut runner = self
            .create(project)
            .ok_or(DialogueRunnersError::ProjectNotLoaded(project.id()))?;
        runner.try_start_node(node)?;
        Ok(self.commands.spawn(runner))
    }

    /// The underlying [`DialogueRunner`]
    pub fn get(&self, entity: Entity) -> Option<&DialogueRunner> {
        self.runners.get(entity).ok().map(|(_, runner)| runner)
    }

    /// The underlying [`DialogueRunner`], mutably
    pub fn get_mut(&mut self, entity: Entity) -> Option<Mut<'_, DialogueRunner>> {
        self.runners.get_mut(entity).ok().map(|(_, runner)| runner)
    }

    /// An iterator over all runners and their entities.
    pub fn iter(&self) -> impl Iterator<Item = (Entity, &DialogueRunner)> {
        self.runners.iter()
    }

    /// An iterator over runners whose dialogues are currently running.
    pub fn running(&self) -> impl Iterator<Item = (Entity, &DialogueRunner)> {
        self.iter().filter(|(_, runner)| runner.is_running())
    }

    /// Runners bound to the given project.
    pub fn for_project(
        &self,
        project: impl Into<AssetId<YarnProject>>,
    ) -> impl Iterator<Item = (Entity, &DialogueRunner)> {
        let id = project.into();
        self.iter()
            .filter(move |(_, runner)| runner.yarn_project.id() == id)
    }

    /// The project a runner is bound to.
    pub fn project_of(&self, entity: Entity) -> Option<&Handle<YarnProject>> {
        self.get(entity).map(|runner| &runner.yarn_project)
    }

    fn runner_mut(&mut self, entity: Entity) -> Result<Mut<'_, DialogueRunner>> {
        self.get_mut(entity)
            .ok_or(DialogueRunnersError::NoRunner(entity))
    }

    fn runner(&self, entity: Entity) -> Result<&DialogueRunner> {
        self.get(entity)
            .ok_or(DialogueRunnersError::NoRunner(entity))
    }

    /// See [`DialogueRunner::try_start_node`].
    pub fn start_node(&mut self, entity: Entity, node: impl AsRef<str>) -> Result<()> {
        self.runner_mut(entity)?.try_start_node(node)?;
        Ok(())
    }

    /// See [DialogueRunner::continue_in_next_update]
    pub fn continue_dialogue(&mut self, entity: Entity) -> Result<()> {
        let mut runner = self.runner_mut(entity)?;
        runner.continue_in_next_update().map_err(|e| match e {
            DialogueRunnersError::NotRunning(_) => DialogueRunnersError::NotRunning(Some(entity)),
            DialogueRunnersError::WaitingForOptionSelection(_) => {
                DialogueRunnersError::WaitingForOptionSelection(Some(entity))
            }
            _ => unreachable!(),
        })?;
        Ok(())
    }

    /// See [`DialogueRunner::select_option`].
    pub fn select_option(&mut self, entity: Entity, option: OptionId) -> Result<()> {
        self.runner_mut(entity)?.select_option(option)?;
        Ok(())
    }

    /// See [`DialogueRunner::stop`]. Does nothing if the runner isn't running.
    pub fn stop(&mut self, entity: Entity) -> Result<()> {
        let mut runner = self.runner_mut(entity)?;
        if runner.is_running() {
            runner.stop();
        }
        Ok(())
    }

    /// Rebinds a runner to a different project, keeping its configuration and
    /// variables. Stops the dialogue if it was running.
    pub fn set_project(&mut self, entity: Entity, project: &Handle<YarnProject>) -> Result<()> {
        let yarn_project = self
            .projects
            .get(project)
            .ok_or(DialogueRunnersError::ProjectNotLoaded(project.id()))?;
        let mut runner = self
            .runners
            .get_mut(entity)
            .map(|(_, runner)| runner)
            .map_err(|_| DialogueRunnersError::NoRunner(entity))?;
        if runner.is_running() {
            runner.stop();
        }
        runner.yarn_project = project.clone();
        runner.reload_from_project(yarn_project);
        Ok(())
    }

    /// Reads a variable from a runner's storage. `name` includes the `$`.
    pub fn variable(&self, entity: Entity, name: &str) -> Result<YarnValue> {
        self.runner(entity)?
            .variable_storage()
            .get(name)
            .map_err(DialogueRunnersError::VariableStorage)
    }

    /// Writes a variable into a runner's storage. `name` includes the `$`.
    pub fn set_variable(
        &mut self,
        entity: Entity,
        name: impl Into<String>,
        value: impl Into<YarnValue>,
    ) -> Result<()> {
        self.runner_mut(entity)?
            .variable_storage_mut()
            .set(name.into(), value.into())
            .map_err(DialogueRunnersError::VariableStorage)?;
        Ok(())
    }

    /// Sets text and asset language for one runner. Prefer this over
    /// [`DialogueRunner::set_language`] as a non-panicking variant.
    pub fn set_language(&mut self, entity: Entity, language: impl Into<Language>) -> Result<()> {
        let language = language.into();
        let mut runner = self.runner_mut(entity)?;
        if !runner.localizations.supports_language(&language) {
            return Err(DialogueRunnersError::UnsupportedLanguage { entity, language });
        }
        runner.set_language(language);
        Ok(())
    }

    /// Sets the language on every runner, skipping ones whose project doesn't
    /// support it. Returns the runners that were skipped.
    pub fn set_language_all(&mut self, language: impl Into<Language>) -> Vec<Entity> {
        let language = language.into();
        let mut skipped = Vec::new();
        for (entity, mut runner) in &mut self.runners {
            if runner.localizations.supports_language(&language) {
                runner.set_language(language.clone());
            } else {
                skipped.push(entity);
            }
        }
        skipped
    }

    /// Languages supported by a project.
    pub fn supported_languages(
        &self,
        project: impl Into<AssetId<YarnProject>>,
    ) -> Option<Localizations> {
        self.project(project).map(YarnProject::localizations)
    }

    /// Stops every running dialogue, e.g. on scene change or when opening a menu.
    pub fn stop_all(&mut self) {
        for (_, mut runner) in &mut self.runners {
            if runner.is_running() {
                runner.stop();
            }
        }
    }

    /// Despawns every runner bound to `project`.
    pub fn despawn_for_project(&mut self, project: impl Into<AssetId<YarnProject>>) {
        let entities: Vec<Entity> = self
            .for_project(project)
            .map(|(entity, _)| entity)
            .collect();
        for entity in entities {
            self.commands.entity(entity).despawn();
        }
    }
}
