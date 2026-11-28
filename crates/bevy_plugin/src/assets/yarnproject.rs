use std::path::{Path, PathBuf};

#[cfg(all(not(target_arch = "wasm32"), not(target_os = "android")))]
use crate::plugin::AssetRoot;
use crate::prelude::*;
use anyhow::ensure;
use bevy::{
    asset::{
        AssetLoader, AssetPath, LoadContext,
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
        self.compiled.program.program()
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
    ///
    /// A `localisation` entry for the base language provides the base language's
    /// assets folder. Its strings file is ignored, since base language lines come
    /// from the compiled project. Paths are resolved relative to the `.yarnproject` file.
    pub fn localizations(&self) -> Localizations {
        let project_path = AssetPath::from_path(&self.path()).into_owned();
        // `resolve_embed` resolves relative to the project file's folder and normalizes `..`,
        // so the same file always gets the same asset path.
        let resolve = |path: &String| {
            project_path
                .resolve_embed(&AssetPath::parse(path))
                .path()
                .to_path_buf()
        };
        let base_language = &self.project.base_language;
        let base_localization = Localization {
            language: base_language.clone().into(),
            strings_file: None,
            assets_sub_folder: self
                .project
                .localisation
                .get(base_language)
                .and_then(|info| info.assets.as_ref())
                .map(resolve),
        };
        let mut translations: Vec<_> = self
            .project
            .localisation
            .iter()
            .filter(|(language, _)| *language != base_language)
            .map(|(language, info)| Localization {
                language: language.into(),
                strings_file: info.strings.as_ref().map(resolve),
                assets_sub_folder: info.assets.as_ref().map(resolve),
            })
            .collect();
        translations.sort_by_key(|localization| localization.language.to_string());
        Localizations {
            base_localization,
            translations,
        }
    }
}

#[derive(TypePath)]
pub(crate) struct YarnProjectFileLoader {
    asset_server: AssetServer,
    /// Filesystem folder of the default asset source; `ysc` needs real paths.
    #[cfg(all(not(target_arch = "wasm32"), not(target_os = "android")))]
    asset_root: PathBuf,
    #[cfg(all(not(target_arch = "wasm32"), not(target_os = "android")))]
    ysc_settings: YscSettings,
}
impl FromWorld for YarnProjectFileLoader {
    fn from_world(world: &mut World) -> Self {
        Self {
            asset_server: world.get_asset_server().clone(),
            #[cfg(all(not(target_arch = "wasm32"), not(target_os = "android")))]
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

        let asset_path = load_context.path().clone();
        let source = self
            .asset_server
            .get_source(asset_path.source().clone_owned())?;

        // all ysc calls go here. only accepts the default asset source.
        #[cfg(all(not(target_arch = "wasm32"), not(target_os = "android")))]
        if self.asset_server.watching_for_changes()
            && !matches!(asset_path.source(), bevy::asset::io::AssetSourceId::Default)
        {
            warn!(
                "Not recompiling {asset_path}: hot recompilation with ysc only supports the default asset source. Using its precompiled output instead."
            );
        } else if self.asset_server.watching_for_changes() {
            // mark the assets as dependencies without loading them as full assets.
            // we dont need the full file because we only read output from the compiled data.
            let parent_folder = asset_path.parent().unwrap();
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
    let stem = yarnproject_path
        .file_stem()
        .expect("yarnproject path must name a file")
        .to_string_lossy();
    let path = yarnproject_path
        .parent()
        .expect("parent must exist")
        .join(format!("{stem}{suffix}"));
    let mut bytes = vec![];
    // note: using load_context.read_asset_bytes here would cause an
    // infinite loop after ysc compilation, so just read directly.
    let mut file = reader.read(&path).await?;
    bevy::asset::io::Reader::read_to_end(&mut file, &mut bytes).await?;
    T::from_slice(&bytes).map_err(anyhow::Error::from)
}

pub fn plugin(app: &mut App) {
    app.init_asset::<YarnProject>()
        .register_asset_reflect::<YarnProject>()
        .init_asset_loader::<YarnProjectFileLoader>();
}
