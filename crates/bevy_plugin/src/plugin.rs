use crate::prelude::*;
#[cfg(not(target_arch = "wasm32"))]
use bevy::asset::io::file::FileAssetReader;
use bevy::prelude::*;
use std::path::PathBuf;

mod yarn_project_source;

/// The plugin that provides all Yarn Spinner functionality.
/// This plugin will recursively search the assets root for .yarnproject files
/// and load them as [`YarnProjectFile`] assets.
#[derive(Debug, Default)]
pub struct YarnSpinnerPlugin;
impl Plugin for YarnSpinnerPlugin {
    fn build(&self, app: &mut App) {
        app.register_yarn_types()
            .register_asset_root()
            .register_sub_plugins();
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
        self.add_plugins(crate::assets::plugin)
            .add_plugins(crate::localization::localization_plugin)
            .add_plugins(crate::dialogue_runner::dialogue_plugin)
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
