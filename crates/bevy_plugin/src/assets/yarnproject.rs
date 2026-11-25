use std::{
    path::{Path, PathBuf},
    process::{ExitStatus, Stdio},
};

use crate::{plugin::AssetRoot, prelude::*};
use anyhow::ensure;
use bevy::{
    asset::{
        AssetLoader, AsyncReadExt, LoadContext,
        io::{ErasedAssetReader, Reader, embedded::GetAssetServer},
    },
    platform::collections::HashMap,
    prelude::*,
};
use yarnspinner::core::{FromSlice, YscLines, YscMetadata};

/// A .yarnproject file, loaded alongside all of its dependent files.
/// If asset hot reloading is enabled, the loader for this asset will recompile the yarnproject
/// whenever it or any of its globbed yarn files are changed.
#[derive(Debug, Clone, PartialEq, Reflect, Asset)]
#[reflect(Debug, PartialEq)]
pub struct YarnProject {
    /// Raw project file, see [`yarnspinner::core::Project`]
    project: Project,
    /// Compiled data loaded from *-Lines.csv, *-Metadata.csv, and *.yarnc files.
    compiled: CompiledProject,
}

impl YarnProject {
    /// Gets the asset's underlying [`Project`]
    pub fn project(&self) -> &Project {
        &self.project
    }
    /// Gets the asset's [`YscLines`]
    pub fn lines(&self) -> &YscLines {
        &self.compiled.lines
    }
    /// Gets the asset's [`YscMetadata`]
    pub fn metadata(&self) -> &YscMetadata {
        &self.compiled.metadata
    }
    /// Gets the asset's [`YarnProgram`]
    pub fn program(&self) -> &YarnProgram {
        &self.compiled.program.program()
    }
    /// Gets line metadata, i.e. tags
    pub fn line_metadata(&self, line_id: &LineId) -> Option<&[String]> {
        self.compiled.line_metadata(line_id)
    }

    /// Gets all line texts
    pub fn texts(&self) -> impl Iterator<Item = (&LineId, &str)> {
        self.compiled.texts()
    }

    /// Returns the headers for the given node.
    pub fn node_headers<'a>(&'a self, node_name: &str) -> Option<HashMap<&'a str, Vec<&'a str>>> {
        self.compiled
            .program
            .program()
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

    /// Returns the path to this .yarnproject file, relative to the assets directory.
    pub fn path(&self) -> PathBuf {
        // safety: set while loading
        self.project().path.clone().unwrap()
    }

    /// Returns the [`Localizations`] of this project.
    pub fn localizations(&self) -> Localizations {
        let base_localization = Localization {
            language: self.project.base_language.clone().into(),
            strings_file: None,
            assets_sub_folder: None,
        };
        let path = self.path();
        let path = path.parent().unwrap();
        let translations = self
            .project
            .localisation
            .iter()
            .map(|(language, info)| Localization {
                language: language.into(),
                strings_file: info.strings.as_ref().map(|p| path.join(p)),
                assets_sub_folder: info.assets.as_ref().map(|p| path.join(p)),
            })
            .collect();
        Localizations {
            base_localization,
            translations,
        }
    }

    /// Constructs a [`DialogueRunner`] from this project using all defaults of
    /// [`DialogueRunnerBuilder`] . This is a convenience method for calling
    /// [`DialogueRunnerBuilder::build`] on an unconfigured builder returned by
    /// [`YarnProject::build_dialogue_runner`].
    pub fn create_dialogue_runner(
        &self,
        commands: &mut Commands,
        asset_server: AssetServer,
        handle: Handle<Self>,
    ) -> DialogueRunner {
        self.build_dialogue_runner(commands, asset_server, handle)
            .build()
    }

    /// Constructs a [`DialogueRunnerBuilder`] that can be used to customize the
    /// construction of a [`DialogueRunner`] from this project.
    pub fn build_dialogue_runner(
        &self,
        commands: &mut Commands,
        asset_server: AssetServer,
        handle: Handle<Self>,
    ) -> DialogueRunnerBuilder {
        DialogueRunnerBuilder::from_yarn_project(commands, asset_server, &self, handle)
    }
}

#[derive(TypePath)]
pub(crate) struct YarnProjectFileLoader {
    asset_server: AssetServer,
    asset_root: PathBuf,
    #[cfg(all(not(target_arch = "wasm32"), not(target_os = "android")))]
    ysc_settings: YscSettings,
}
impl FromWorld for YarnProjectFileLoader {
    fn from_world(world: &mut World) -> Self {
        Self {
            asset_server: world.get_asset_server().clone(),
            asset_root: world.get_resource::<AssetRoot>().unwrap().0.clone(),
            #[cfg(all(not(target_arch = "wasm32"), not(target_os = "android")))]
            ysc_settings: world.get_resource::<YscSettings>().unwrap().clone(),
        }
    }
}

impl AssetLoader for YarnProjectFileLoader {
    type Asset = YarnProject;
    type Settings = ();
    type Error = anyhow::Error;
    async fn load(
        &self,
        reader: &mut dyn Reader,
        _settings: &(),
        load_context: &mut LoadContext<'_>,
    ) -> Result<Self::Asset, Self::Error> {
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).await?;
        let project: Project = serde_json::from_slice(&bytes)?;
        ensure!(
            project.project_file_version == CURRENT_PROJECT_FILE_VERSION,
            "Project file version must be {}",
            CURRENT_PROJECT_FILE_VERSION
        );

        let parent_folder = load_context.path().parent().unwrap();
        let asset_path = load_context.path().clone();
        let source = self
            .asset_server
            .get_source(asset_path.source().clone_owned())?;

        // all ysc calls go here
        #[cfg(all(not(target_arch = "wasm32"), not(target_os = "android")))]
        if self.asset_server.watching_for_changes() {
            // mark the assets as dependencies without loading them as full assets.
            // we dont need the full file because we only read output from the compiled data.
            let path = self.asset_root.join(load_context.path().path());
            let sources = self.ysc_settings.list_sources(&path)?;
            for filepath in sources {
                load_context
                    .read_asset_bytes(parent_folder.path().join(filepath))
                    .await?;
            }

            let exit_status = self.ysc_settings.compile(&path)?;
            ensure!(exit_status.success(), "ysc failed to compile {path:?}",);
        }

        // load in compilation artifacts. these don't need to be Assets. Doing
        // it this way keeps the load atomic.
        let reader = source.reader();
        let lines = load_dep("-Lines.csv", asset_path.path(), reader).await?;
        let metadata = load_dep("-Metadata.csv", asset_path.path(), reader).await?;
        let program = load_dep(".yarnc", asset_path.path(), reader).await?;

        let compiled = CompiledProject {
            program,
            lines,
            metadata,
        };

        Ok(YarnProject {
            project: project.with_path(asset_path.path().to_path_buf()),
            compiled,
        })
    }
    fn extensions(&self) -> &[&str] {
        &["yarnproject"]
    }
}

/// Parameters passed to `ysc`.
/// Insert this resource before the project loads to override the defaults.
/// Includes helper functions for running (synchronous) calls to ysc. To run
/// these async, use an [`IoTaskPool`](bevy::tasks::IoTaskPool)
#[derive(Debug, Clone, PartialEq, Eq, Resource, Reflect)]
#[reflect(Debug, Resource, Default, PartialEq)]
pub struct YscSettings {
    /// The `ysc` executable. Only used when hot reloading is on, and never on
    /// wasm or android. If `None`, uses the `YSC` environment variable, falling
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
        let buf = String::from_utf8(res.stdout).map_err(|e| std::io::Error::other(e))?;
        Ok(buf.lines().map(|s| s.to_owned()).collect::<Vec<_>>())
    }
}

/// Loads in extra file types without marking them as load dependencies.
async fn load_dep<T: FromSlice, P: AsRef<Path>>(
    suffix: &str,
    yarnproject_path: P,
    reader: &dyn ErasedAssetReader,
) -> Result<T, anyhow::Error>
where
    T::Error: Send + Sync + 'static,
{
    let yarnproject_path = yarnproject_path.as_ref();
    let name = yarnproject_path
        .to_string_lossy()
        .replace(".yarnproject", suffix);
    let path = yarnproject_path
        .parent()
        .expect("parent must exist")
        .join(name);
    let mut bytes = vec![];
    // note: using load_context.read_asset_bytes here would cause an
    // infinite loop after ysc compilation, so just read directly.
    reader.read(&path).await?.read(&mut bytes).await?;
    T::from_slice(&bytes).map_err(|e| anyhow::Error::from(e))
}

pub fn plugin(app: &mut App) {
    app.init_resource::<YscSettings>()
        .init_asset::<YarnProject>()
        .register_asset_reflect::<YarnProject>()
        .init_asset_loader::<YarnProjectFileLoader>();
}
