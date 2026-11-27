//! Execution helpers and settings for the yarnspinner compiler, ysc.

use std::{
    path::{Path, PathBuf},
    process::{ExitStatus, Stdio},
};

use bevy::prelude::*;

/// Parameters passed to `ysc`.
/// To override the defaults, insert this resource *before* adding the
/// [`YarnSpinnerPlugin`](crate::prelude::YarnSpinnerPlugin): the project loader
/// copies the settings when the plugin is added, so later changes have no effect.
/// Includes helper functions for running (synchronous) calls to ysc. To run
/// these async, use an [`IoTaskPool`](bevy::tasks::IoTaskPool)
#[derive(Debug, Clone, PartialEq, Eq, Resource, Reflect)]
#[reflect(Debug, Resource, Default, PartialEq)]
pub struct YscSettings {
    /// The `ysc` executable. Only used when asset hot reloading is on, and never on
    /// wasm or android. Defaults to the `YSC` environment variable, falling
    /// back to `ysc` on the `PATH`.
    pub ysc_path: PathBuf,
}
impl Default for YscSettings {
    fn default() -> Self {
        let ysc_path = std::env::var_os("YSC")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("ysc"));
        Self { ysc_path }
    }
}
impl YscSettings {
    /// Compiles a .yarnproject file. Equivalent to running `ysc compile
    /// $FILE_PATH -o $PARENT_DIR`, where `$PARENT_DIR` is the directory which
    /// contains `$FILE_PATH`
    pub fn compile<P: AsRef<Path>>(&self, file_path: P) -> std::io::Result<ExitStatus> {
        let root = file_path
            .as_ref()
            .parent()
            .ok_or(std::io::Error::other("Parent does not exist."))?;

        std::process::Command::new(&self.ysc_path)
            .args([
                "compile",
                &file_path.as_ref().to_string_lossy(),
                "-o",
                &root.to_string_lossy(),
            ])
            .spawn()?
            .wait()
    }

    /// Returns a vec of all the included .yarn files within the yarnproject,
    /// relative to the .yarnproject. Equivalent to running `ysc list-sources
    /// $FILE_PATH`
    pub fn list_sources<P: AsRef<Path>>(&self, file_path: P) -> std::io::Result<Vec<String>> {
        let child = std::process::Command::new(&self.ysc_path)
            .args(["list-sources", &file_path.as_ref().to_string_lossy()])
            .stdout(Stdio::piped())
            .spawn()?;
        let res = child.wait_with_output()?;
        if !res.status.success() {
            return std::io::Result::Err(std::io::Error::other("ysc failed"));
        }
        let buf = String::from_utf8(res.stdout).map_err(std::io::Error::other)?;
        Ok(buf.lines().map(|s| s.to_owned()).collect::<Vec<_>>())
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<YscSettings>();
}
