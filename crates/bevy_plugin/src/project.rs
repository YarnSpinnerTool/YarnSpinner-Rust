use crate::{prelude::*};
use bevy::asset::{AsAssetId, AssetPath};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use std::fmt::Debug;

pub(crate) fn plugin(app: &mut App) {
    app.add_message::<LoadYarnProjectEvent>();
}

#[derive(Debug, Clone, Copy, Hash, Eq, PartialEq, SystemSet)]
pub(crate) struct CompilationSystemSet;

#[derive(Resource, Debug)]
pub struct YarnProjectRegistry(HashMap<YarnProjectFile, YarnProject>);

/// The compiled Yarn project built from the Yarn files passed to the
/// [`YarnSpinnerPlugin`], or, in the deferred loading case, the Yarn files
/// passed to the [`LoadYarnProjectEvent`].
///
/// Not to be confused with [`YarnProjectFile`], which corresponds to the
/// `.yarnproject` file.
///
/// This [`Resource`](bevy::prelude::Resource) is inserted into the world
/// automatically for you once all files have been loaded and compiled. You can
/// react to this by configuring a system like this:
///
/// ```rust
/// # use bevy::prelude::*;
/// # use bevy_yarnspinner::prelude::*;
/// # let mut app = App::new();
/// app.add_systems(Update, setup_dialogue_runners.run_if(resource_added::<YarnProject>));
///
/// fn setup_dialogue_runners(mut commands: Commands, project: Res<YarnProject>) {
///    let dialogue_runner = project.create_dialogue_runner(&mut commands);
///    commands.spawn(dialogue_runner);
/// }
/// ```
#[derive(Component, Debug)]
pub struct YarnProject {
    pub(crate) localizations: Option<Localizations>,
    pub(crate) project_file: Handle<YarnProjectFile>,
}
impl AsAssetId for YarnProject {
    type Asset = YarnProjectFile;
    fn as_asset_id(&self) -> AssetId<YarnProjectFile> {
        self.project_file.id()
    }
}

impl YarnProject {
    /// Creates a new [`YarnProject`] from a loaded [`YarnProjectFile`].
    /// By default, has no localizations and does not watch for changes.
    /// See [Self::with_localizations], [Self::with_watching_for_changes].
    pub fn new(project_file: Handle<YarnProjectFile>) -> Self {
        YarnProject {
            localizations: None,
            project_file,
        }
    }
    /// Builder for [`YarnProject`]: sets localization values.
    pub fn with_localizations(self, localizations: Localizations) -> Self {
        Self {
            localizations: Some(localizations),
            ..self
        }
    }

    /// Returns the [`Localizations`] of this project, if any. These come from
    /// [`ManualYarnSpinnerPlugin::with_localizations`] or
    /// [`LoadYarnProjectEvent::with_localizations`].
    pub fn localizations(&self) -> Option<&Localizations> {
        self.localizations.as_ref()
    }

    /// Returns the metadata associated with the given [`LineId`], if any. This
    /// can also be accessed on a given [`LocalizedLine`] via its `metadata`
    /// field.
    pub fn line_metadata<'a>(
        &self,
        line_id: &LineId,
    ) -> Option<&'a [String]> {
        self.project_file.line_metadata()
        let metadata = metadata.get(self.metadata.id())?;
        metadata.0.tags(line_id)
    }

    /// Builds a table from each [`LineId`] to its base-language text. Consumed
    /// by [`TextProvider`]s.
    pub(crate) fn text_table<'a>(
        &self,
        lines: &'a Res<Assets<YscLines>>,
    ) -> Option<HashMap<&'a LineId, &'a str>> {
        let lines = lines.get(self.lines.id())?;
        Some(
            lines
                .0
                .iter()
                .map(|line| (&line.id, line.text.as_str()))
                .collect(),
        )
    }

    /// Returns the headers associated with the given node, if it exists.
    pub fn headers_for_node<'a>(
        &self,
        node_name: &str,
        programs: &'a Res<Assets<YscProgram>>,
    ) -> Option<HashMap<&'a str, Vec<&'a str>>> {
        let program = programs.get(self.program.id())?;
        program
            .0
            .nodes
            .get(node_name)?
            .headers
            .iter()
            .fold(HashMap::default(), |mut map: HashMap<_, Vec<_>>, header| {
                map.entry(header.key.as_str())
                    .or_default()
                    .push(header.value.as_str());
                map
            })
            .into()
    }
}

/// Used to late initialize a [`YarnProject`] with a set of Yarn files when
/// using [`YarnSpinnerPlugin::deferred`]. If you know the Yarn files at the
/// start of the game, you should use [`YarnSpinnerPlugin::with_yarn_sources`]
/// instead.
#[derive(Debug, Clone, PartialEq, Eq, Message, Default)]
pub struct LoadYarnProjectEvent {
    pub(crate) yarnproject: Option<AssetPath<'static>>,
    pub(crate) localizations: Option<Localizations>,
}

impl LoadYarnProjectEvent {
    /// See [`ManualYarnSpinnerPlugin::new`]. Shares the same limitations regarding platform support.
    #[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// See [`ManualYarnSpinnerPlugin::with_localizations`].
    #[must_use]
    pub fn with_localizations(mut self, localizations: impl Into<Option<Localizations>>) -> Self {
        let localizations = localizations.into();
        self.localizations = localizations;
        self
    }
}

#[derive(Debug, Clone, Resource, Default)]
pub(crate) struct WatchingForChanges(pub(crate) bool);

// TODO: This should be a resource, not hardcoded.
// ACTUALLY: This will be removed entirely once we recursively scan the assets directory.
pub(crate) const DEFAULT_ASSET_DIR: &str = "dialogue";
