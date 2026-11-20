//! Compiles with `ysc` (external).
//!
//! This will hot-reload any watched yarn files as specified by either the
//! `.yarnproject` file or the [`ManualYarnSpinnerPlugin`]. Hot reloading does
//! not work on wasm and android as they cannot access the filesystem and cannot
//! call external programs
//!
//! If hot reloading is disabled, the compilation step is skipped and the precompiled
//! programs are assumed to be on disk. This means the user will need to run `ysc` at least
//! once, whether that's in the game during the development phase or manually.
//!
//! The precompiled program is then loaded from `{output_dir}/{name}.yarnc`,
//! `{name}-Lines.csv` and `{name}-Metadata.csv`, using ysc's default `{name}`;
//! see [`output_name`].

use crate::prelude::*;
use crate::project::DEFAULT_ASSET_DIR;
use bevy::asset::AsAssetId;
use bevy::prelude::*;
use std::path::{Path, PathBuf};

/// Parameters passed to `ysc`.
/// Insert this resource before the project loads to override the defaults.
#[derive(Debug, Clone, PartialEq, Eq, Resource, Reflect)]
#[reflect(Debug, Resource, Default, PartialEq)]
pub struct YscSettings {
    /// The `ysc` executable. Only used when hot reloading is on, and never on Wasm or Android.
    /// If `None`, uses the `YSC` environment variable, falling back to `ysc` on the `PATH`.
    pub ysc_path: PathBuf,
    /// The directory, relative to the asset root, that `ysc` writes to and that the compiled
    /// program is loaded from. If `None`, uses `dialogue/compiled`.
    pub output_dir: PathBuf,
}
impl Default for YscSettings {
    fn default() -> Self {
        let ysc_path = std::env::var_os("YSC")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("ysc"));
        let output_dir = Path::new(DEFAULT_ASSET_DIR).join("compiled");
        Self {
            ysc_path,
            output_dir,
        }
    }
}

pub(crate) fn plugin(app: &mut App) {
    app.register_type::<YscSettings>()
        .init_resource::<YscSettings>()
        .add_systems(Update, update_yarnprojects);
}

fn update_yarnprojects(
    projects: Query<(&mut YarnProject, Entity), AssetChanged<YarnProject>>,
    files: Res<Assets<YarnProjectFile>>,
    mut commands: Commands,
) {
    for (mut project, entity) in projects {
        if let Some(file) = files.get(project.as_asset_id()) {
            project.lines = file.lines.clone();
            project.metadata = file.metadata.clone();
            project.program = file.program.clone();
        } else {
            commands.entity(entity).despawn();
        }
    }
}
