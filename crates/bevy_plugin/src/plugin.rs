mod yarn_project_source;

pub use yarn_project_source::{YarnProjectSource, YarnProjects, YarnSourceStatus};

use crate::prelude::*;
#[cfg(not(target_arch = "wasm32"))]
use bevy::asset::io::file::FileAssetReader;
use bevy::prelude::*;
use std::path::PathBuf;

/// The plugin that provides all Yarn Spinner functionality.
///
/// Projects are loaded as [`YarnProject`] assets. Either pass their sources to
/// [`YarnSpinnerPlugin::with_projects`] to load them on startup, or load them
/// later through the [`YarnProjects`] resource. Then create runners for them with
/// [`DialogueRunners`].
///
/// Must be added after Bevy's `AssetPlugin`, which is part of `DefaultPlugins`.
#[derive(Debug, Default)]
pub struct YarnSpinnerPlugin {
    sources: Vec<YarnProjectSource>,
}

impl YarnSpinnerPlugin {
    /// A plugin that loads no projects on startup. Load them later through [`YarnProjects`].
    pub fn new() -> Self {
        Self::default()
    }

    /// Loads the given `.yarnproject` files and folders on startup, into [`YarnProjects`].
    ///
    /// ```no_run
    /// # use bevy::prelude::*;
    /// # use bevy_yarnspinner::prelude::*;
    /// App::new().add_plugins((
    ///     DefaultPlugins,
    ///     YarnSpinnerPlugin::with_projects([YarnProjectSource::file(
    ///         "dialogue/hello_world.yarnproject",
    ///     )]),
    /// ));
    /// ```
    pub fn from_sources(sources: impl IntoIterator<Item = impl Into<YarnProjectSource>>) -> Self {
        Self {
            sources: sources.into_iter().map(Into::into).collect(),
        }
    }
}

impl Plugin for YarnSpinnerPlugin {
    fn build(&self, app: &mut App) {
        app.register_yarn_types()
            .register_asset_root()
            .register_sub_plugins();

        let asset_server = app.world().resource::<AssetServer>().clone();
        app.world_mut()
            .resource_mut::<YarnProjects>()
            .load(&asset_server, self.sources.iter().cloned());
    }
}

/// The [`SystemSet`] containing all systems used by the [`YarnSpinnerPlugin`].
#[derive(Debug, Default, Clone, Copy, SystemSet, Eq, PartialEq, Hash)]
pub struct YarnSpinnerSystemSet;

trait YarnApp {
    fn register_yarn_types(&mut self) -> &mut Self;
    fn register_sub_plugins(&mut self) -> &mut Self;
    fn register_asset_root(&mut self) -> &mut Self;
}
impl YarnApp for App {
    fn register_yarn_types(&mut self) -> &mut Self {
        self.register_type::<LineId>()
            .register_type::<yarnspinner::core::Position>()
            .register_type::<YarnValue>()
            .register_type::<yarnspinner::core::InvalidOpCodeError>()
            .register_type::<yarnspinner::core::Program>()
            .register_type::<yarnspinner::core::Node>()
            .register_type::<yarnspinner::core::Header>()
            .register_type::<yarnspinner::core::Instruction>()
            .register_type::<yarnspinner::core::Type>()
            .register_type::<yarnspinner::runtime::Command>()
            .register_type::<yarnspinner::prelude::DialogueOption>()
            .register_type::<OptionId>()
            .register_type::<DialogueEvent>()
            .register_type::<yarnspinner::runtime::Line>()
            .register_type::<yarnspinner::runtime::Diagnosis>()
            .register_type::<yarnspinner::runtime::DiagnosisSeverity>()
            .register_type::<yarnspinner::runtime::MarkupParseError>()
            .register_type::<MarkupAttribute>()
            .register_type::<MarkupValue>()
    }

    fn register_sub_plugins(&mut self) -> &mut Self {
        // ysc must come before assets
        self.add_plugins(crate::ysc::plugin)
            .add_plugins(crate::assets::plugin)
            .add_plugins(yarn_project_source::plugin)
            .add_plugins(crate::dialogue_runner::plugin)
            .add_plugins(crate::line_provider::line_provider_plugin)
            .add_plugins(crate::commands::commands_plugin)
    }

    fn register_asset_root(&mut self) -> &mut Self {
        let asset_plugins: Vec<&AssetPlugin> = self.get_added_plugins();
        let asset_plugin = asset_plugins.into_iter().next().expect("Yarn Spinner requires access to the Bevy asset plugin. Please add `YarnSpinnerPlugin` after `AssetPlugin`, which is commonly added as part of the `DefaultPlugins`");
        let path_str = asset_plugin.file_path.clone();

        #[cfg(not(target_arch = "wasm32"))]
        let path = {
            let path = FileAssetReader::get_base_path().join(path_str);
            std::path::absolute(&path).unwrap_or(path)
        };
        #[cfg(target_arch = "wasm32")]
        let path = PathBuf::from(path_str);

        self.insert_resource(AssetRoot(path))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Resource)]
pub(crate) struct AssetRoot(pub(crate) PathBuf);
