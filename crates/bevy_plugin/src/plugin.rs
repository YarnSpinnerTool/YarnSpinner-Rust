use crate::prelude::*;
use crate::project::{LoadYarnProjectEvent, WatchingForChanges};
#[cfg(not(target_arch = "wasm32"))]
use bevy::asset::io::file::FileAssetReader;
use bevy::prelude::*;
use std::path::PathBuf;
pub use yarn_project_source::YarnProjectSource;

mod yarn_project_source;

/// The plugin that provides all Yarn Spinner functionality. This is split into
/// two APIs, [`ProjectYarnSpinnerPlugin`], and
/// [`DeferredYarnSpinnerPlugin`]. Each specifies their own manner of loading in
/// `.yarn` files. See their documentation for more details.
#[derive(Debug, Default)]
pub struct YarnSpinnerPlugin;
impl YarnSpinnerPlugin {
    /// Use this API to load yarn files from a `.yarnproject` file.
    pub fn from_yarnproject(source: impl Into<YarnProjectSource>) -> ProjectYarnSpinnerPlugin {
        ProjectYarnSpinnerPlugin::new(source.into())
    }
    /// Use this API when you do not know ahead of time where the yarn spinner
    /// files will be. This plugin is always added. In order to load yarn files,
    /// you must send the [`LoadYarnProjectEvent`]. The Manual and Project
    /// plugin varieties are front-ends which will send these for you.
    pub fn deferred() -> DeferredYarnSpinnerPlugin {
        DeferredYarnSpinnerPlugin
    }
}

/// The [`SystemSet`] containing all systems used by the [`YarnSpinnerPlugin`].
#[derive(Debug, Default, Clone, Copy, SystemSet, Eq, PartialEq, Hash)]
pub struct YarnSpinnerSystemSet;

#[derive(Resource)]
struct AllYarnProjectsLoaded;

// A bit of a misnomer for now but that will be fixed on multiple source support.
#[derive(Resource)]
struct YarnProjectHandles(pub(crate) Handle<YarnProjectFile>);

/// This plugin loads in yarn projects as specified in `.yarnproject` files.
/// This will translate the loaded file into a [`YarnProject`] [`Resource`].
/// We currently only support loading a single yarn project.
// TODO: in other implementations, projects corresponded with a `DialogueRunner`
// That would take some refactoring -- currently this plugin only supports
// a single yarn project per app.
#[derive(Debug)]
pub struct ProjectYarnSpinnerPlugin {
    source: YarnProjectSource,
}
impl ProjectYarnSpinnerPlugin {
    /// Create a new [`ProjectYarnSpinnerPlugin`] from a [`YarnProjectSource`].
    // When we support multiple, this will either become Default() with an empty
    // check, or a HashSet of sources. I prefer safety by construction, so a
    // HashSet would be ideal here.
    pub fn new(source: YarnProjectSource) -> Self {
        Self { source }
    }
}
impl Plugin for ProjectYarnSpinnerPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(DeferredYarnSpinnerPlugin).add_systems(
            Update,
            watch_yarnproject_load.run_if(not(resource_exists::<AllYarnProjectsLoaded>)),
        );
        // must come after DeferredYarnSpinnerPlugin::register_asset_root
        {
            let world = app.world();
            let asset_server = world.resource::<AssetServer>();
            let handles = YarnProjectHandles(self.source.load(asset_server));
            app.insert_resource(handles);
        }
    }
}

fn watch_yarnproject_load(
    mut commands: Commands,
    handles: Res<YarnProjectHandles>,
    asset_server: Res<AssetServer>,
) {
    let source = handles.0.id();
    if asset_server
        .recursive_dependency_load_state(source)
        .is_failed()
    {
        error!("Failed to load yarn project. Ensure that the specified yarn files exist.");
        commands.insert_resource(AllYarnProjectsLoaded);
        return;
    }
    if !asset_server.is_loaded_with_dependencies(source) {
        return;
    }
    commands.insert_resource(AllYarnProjectsLoaded);

    commands.write_message(LoadYarnProjectEvent {
        yarnproject: handles.0.path().cloned(),
        // TODO: Enabling this fails because we need to generate the line numbers.
        // This will come with ysc support.
        localizations: None, //Some(localizations),
    });
}

/// The deferred version of [`YarnSpinnerPlugin`]. Created by [`YarnSpinnerPlugin::deferred`].
/// Will not load any Yarn files until a [`LoadYarnProjectEvent`] is sent.
///
/// This plugin is also added by [`ManualYarnSpinnerPlugin`] and
/// [`ProjectYarnSpinnerPlugin`]. Don't add it twice!
#[derive(Debug, Default)]
pub struct DeferredYarnSpinnerPlugin;

impl Plugin for DeferredYarnSpinnerPlugin {
    fn build(&self, app: &mut App) {
        app.register_yarn_types()
            .register_sub_plugins()
            .register_watching_for_changes()
            .register_asset_root();
    }
}

trait YarnApp {
    fn register_yarn_types(&mut self) -> &mut Self;
    fn register_sub_plugins(&mut self) -> &mut Self;
    fn register_watching_for_changes(&mut self) -> &mut Self;
    fn register_asset_root(&mut self) -> &mut Self;
}
impl YarnApp for App {
    fn register_yarn_types(&mut self) -> &mut Self {
        self.register_type::<YarnFile>()
            .register_type::<LineId>()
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
        self.add_plugins(crate::assets::plugin)
            .add_plugins(crate::localization::localization_plugin)
            .add_plugins(crate::dialogue_runner::dialogue_plugin)
            .add_plugins(crate::line_provider::line_provider_plugin)
            .add_plugins(crate::project::plugin)
            .add_plugins(crate::commands::commands_plugin)
    }

    fn register_watching_for_changes(&mut self) -> &mut Self {
        let asset_server = self
            .world()
            .get_resource::<AssetServer>()
            .expect(ASSET_ERROR);

        let watching_for_changes = asset_server.watching_for_changes();
        self.insert_resource(WatchingForChanges(watching_for_changes))
    }

    fn register_asset_root(&mut self) -> &mut Self {
        let asset_plugin = get_asset_plugin(self);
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

fn get_asset_plugin(app: &App) -> &AssetPlugin {
    let asset_plugins: Vec<&AssetPlugin> = app.get_added_plugins();
    asset_plugins.into_iter().next().expect(ASSET_ERROR)
}

const ASSET_ERROR: &str = "Yarn Spinner requires access to the Bevy asset plugin. \
    Please add `YarnSpinnerPlugin` after `AssetPlugin`, which is commonly added as part of the `DefaultPlugins`";

#[derive(Debug, Clone, PartialEq, Eq, Hash, Resource)]
pub(crate) struct AssetRoot(pub(crate) PathBuf);
