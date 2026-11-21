use std::{
    path::{Path, PathBuf},
    process::ExitStatus,
};

use crate::{plugin::AssetRoot, prelude::*};
use anyhow::ensure;
use bevy::{
    asset::{
        AssetLoader, AssetPath, LoadContext,
        io::{ErasedAssetReader, Reader, embedded::GetAssetServer},
    },
    platform::collections::HashMap,
    prelude::*,
    tasks::futures_lite::StreamExt,
};
use yarnspinner::core::{YscLines, YscMetadata};

/// A .yarnproject file.
#[derive(Debug, Clone, PartialEq, Reflect, Asset)]
#[reflect(Debug, PartialEq)]
pub struct YarnProjectFile {
    /// Raw project file, see [`yarnspinner::core::Project`]
    project: Project,
    /// Compiled data loaded from *-Lines.csv, *-Metadata.csv, and *.yarnc files.
    compiled: CompiledFile,
}

impl YarnProjectFile {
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
        &self.compiled.program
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

    /// Returns the [`Localizations`] of this project, if any.
    pub fn localizations(&self) -> Option<Localizations> {
        let base_localization: Localization = (&self.project.base_language).into();
        let path = self.path();
        let translations = self
            .project
            .localisation
            .iter()
            .filter_map(|(language, info)| {
                info.strings
                    .as_ref()
                    .zip(info.assets.as_ref())
                    .map(|(strings, assets)| Localization {
                        language: language.into(),
                        strings_file: path.join(strings),
                        assets_sub_folder: path.join(assets),
                    })
            })
            .collect();
        Some(Localizations {
            base_localization,
            translations,
        })
    }

    /// Constructs a [`DialogueRunner`] from this project using all defaults of
    /// [`DialogueRunnerBuilder`] . This is a convenience method for calling
    /// [`DialogueRunnerBuilder::build`] on an unconfigured builder returned by
    /// [`YarnProject::build_dialogue_runner`].
    pub fn create_dialogue_runner(&self, commands: &mut Commands) -> DialogueRunner {
        self.build_dialogue_runner(commands).build()
    }

    /// Constructs a [`DialogueRunnerBuilder`] that can be used to customize the
    /// construction of a [`DialogueRunner`] from this project.
    pub fn build_dialogue_runner(&self, commands: &mut Commands) -> DialogueRunnerBuilder {
        DialogueRunnerBuilder::from_yarn_project(self, commands)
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
    type Asset = YarnProjectFile;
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
        let file_name = load_context.path().path().to_owned();
        let file_name = file_name.file_name().unwrap().to_string_lossy();

        let asset_path = load_context.path().clone();
        let project_dir = asset_path
            .path()
            .parent()
            .unwrap_or(Path::new(""))
            .to_path_buf();
        let source = self
            .asset_server
            .get_source(asset_path.source().clone_owned())?;

        // recompile on change if watching
        #[cfg(all(not(target_arch = "wasm32"), not(target_os = "android")))]
        if self.asset_server.watching_for_changes() {
            let mut found = Vec::new();
            walk(source.reader(), &project_dir, &mut found).await?;

            let files = found
                .into_iter()
                .filter_map(|p| {
                    p.strip_prefix(&project_dir)
                        .is_ok_and(|rel| project.is_matching_path_relative(rel))
                        .then_some(
                            AssetPath::from_path_buf(p)
                                .with_source(asset_path.source().clone_owned()),
                        )
                })
                .collect::<Vec<_>>();

            // mark the assets as dependencies without loading them as full assets.
            // we dont need the full file because we only read output from the compiled data.
            for file in files {
                load_context.read_asset_bytes(file).await?;
            }

            let exit_status = self
                .ysc_settings
                .compile(self.asset_root.join(load_context.path().path()))?;

            ensure!(
                exit_status.success(),
                "ysc failed to compile {}",
                load_context.path()
            );
        }

        // load in precompiled assets
        // again, these don't need to be Assets. keeps the load atomic.
        let lines_name = file_name.replace(".yarnproject", "-Lines.csv");
        let lines_path = parent_folder.path().join(lines_name);
        let lines = load_context.read_asset_bytes(lines_path).await?;
        let lines = YscLines::from_bytes(&lines)?;

        let metadata_name = file_name.replace(".yarnproject", "-Metadata.csv");
        let metadata_path = parent_folder.path().join(metadata_name);
        let metadata = load_context.read_asset_bytes(metadata_path).await?;
        let metadata = YscMetadata::from_bytes(&metadata)?;

        let program_name = file_name.replace(".yarnproject", ".yarnc");
        let program_path = parent_folder.path().join(program_name);
        let program = load_context.read_asset_bytes(program_path).await?;
        let program = YarnProgram::from_bytes(&program)?;

        let compiled = CompiledFile {
            program,
            lines,
            metadata,
        };

        Ok(YarnProjectFile {
            project: project.with_path(asset_path.path().to_path_buf()),
            compiled,
        })
    }
    fn extensions(&self) -> &[&str] {
        &["yarnproject"]
    }
}

async fn walk(
    reader: &dyn ErasedAssetReader,
    dir: &Path,
    out: &mut Vec<PathBuf>,
) -> Result<(), Error> {
    let mut stack = vec![dir.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let mut entries = reader.read_directory(&dir).await?;
        while let Some(path) = entries.next().await {
            if reader.is_directory(&path).await? {
                stack.push(path);
            } else {
                out.push(path);
            }
        }
    }
    Ok(())
}

/// Parameters passed to `ysc`.
/// Insert this resource before the project loads to override the defaults.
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
    /// Compiles a .yarnproject file.
    pub(crate) fn compile(&self, file_path: PathBuf) -> std::io::Result<ExitStatus> {
        let root = file_path
            .parent()
            .ok_or(std::io::Error::other("Parent does not exist."))?;

        std::process::Command::new(&self.ysc_path)
            .args([
                "compile",
                &file_path.to_string_lossy(),
                "-o",
                &root.to_string_lossy(),
            ])
            .spawn()?
            .wait()
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<YscSettings>()
        .init_asset::<YarnProjectFile>()
        .register_asset_reflect::<YarnProjectFile>()
        .init_asset_loader::<YarnProjectFileLoader>();
}
