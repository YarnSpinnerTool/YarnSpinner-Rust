use std::path::{Path, PathBuf};

use crate::{plugin::AssetRoot, prelude::*};
use anyhow::ensure;
use bevy::{
    asset::{
        AssetLoader, AssetPath, LoadContext,
        io::{ErasedAssetReader, Reader, embedded::GetAssetServer},
    },
    platform::collections::HashSet,
    prelude::*,
    tasks::futures_lite::StreamExt,
};

/// A .yarnproject file.
#[derive(Debug, Clone, PartialEq, Reflect, Asset)]
#[reflect(Debug, PartialEq)]
pub struct YarnProjectFile {
    /// Raw project file, see [`yarnspinner::core::Project`]
    pub(crate) project: Project,
    /// All the files this .yarnproject file globs, loaded as asset dependencies.
    #[dependency]
    pub(crate) files: HashSet<Handle<YarnFile>>,
    #[dependency]
    pub(crate) program: Handle<YscProgram>,
    #[dependency]
    pub(crate) lines: Handle<YscLines>,
    #[dependency]
    pub(crate) metadata: Handle<YscMetadata>,
}

impl YarnProjectFile {
    /// Gets the asset's underlying [`Project`]
    pub fn project(&self) -> &Project {
        &self.project
    }

    /// Gets all the associated [`YarnFile`]s for this project.
    pub fn files(&self) -> &HashSet<Handle<YarnFile>> {
        &self.files
    }
}

#[derive(TypePath)]
pub(crate) struct YarnProjectFileLoader {
    asset_server: AssetServer,
    asset_root: PathBuf,
}
impl FromWorld for YarnProjectFileLoader {
    fn from_world(world: &mut World) -> Self {
        Self {
            asset_server: world.get_asset_server().clone(),
            asset_root: world.get_resource::<AssetRoot>().unwrap().0.clone(),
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

        // recompile on change if watching
        #[cfg(all(not(target_arch = "wasm32"), not(target_os = "android")))]
        if self.asset_server.watching_for_changes() {
            yarnspinner_build_scripts::compile(
                &load_context.path().to_string(),
                &self.asset_root.to_string_lossy(),
            );
        }

        let parent_folder = load_context.path().parent().unwrap();
        let file_name = load_context.path().path().to_owned();
        let file_name = file_name.file_name().unwrap().to_string_lossy();

        // must be precompiled
        let lines_name = file_name.replace(".yarnproject", "-Lines.csv");
        let lines_path = parent_folder.path().join(lines_name);
        let lines = load_context.load::<YscLines>(lines_path);

        let metadata_name = file_name.replace(".yarnproject", "-Metadata.csv");
        let metadata_path = parent_folder.path().join(metadata_name);
        let metadata = load_context.load::<YscMetadata>(metadata_path);

        let program_name = file_name.replace(".yarnproject", ".yarnc");
        let program_path = parent_folder.path().join(program_name);
        let program = load_context.load::<YscProgram>(program_path);

        let asset_path = load_context.path().clone();
        let project_dir = asset_path
            .path()
            .parent()
            .unwrap_or(Path::new(""))
            .to_path_buf();
        let source = self
            .asset_server
            .get_source(asset_path.source().clone_owned())?;

        let mut found = Vec::new();
        walk(source.reader(), &project_dir, &mut found).await?;

        let files = found
            .into_iter()
            .filter(|p| {
                p.strip_prefix(&project_dir)
                    .is_ok_and(|rel| project.is_matching_path_relative(rel))
            })
            .map(|p| {
                let path =
                    AssetPath::from_path_buf(p).with_source(asset_path.source().clone_owned());
                load_context.load::<YarnFile>(path)
            })
            .collect();

        Ok(YarnProjectFile {
            project: project.with_path(asset_path.path().to_path_buf()),
            files,
            program,
            lines,
            metadata,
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

pub fn plugin(app: &mut App) {
    app.init_asset::<YarnProjectFile>()
        .register_asset_reflect::<YarnProjectFile>()
        .init_asset_loader::<YarnProjectFileLoader>();
}
