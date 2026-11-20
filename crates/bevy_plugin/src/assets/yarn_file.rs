use crate::prelude::*;
use bevy::asset::io::Reader;
use bevy::prelude::*;
use bevy::reflect::TypePath;

use anyhow::Result;
use bevy::asset::{AssetLoader, LoadContext};
/// A Yarn file. These will mostly be created by loading them from disk with the [`AssetServer`].
///
/// This only holds the file's name and source; compilation happens externally via `ysc`.
#[derive(Debug, Clone, Eq, PartialEq, Hash, Reflect, Asset, Serialize, Deserialize)]
#[reflect(Debug, PartialEq, Hash, Serialize, Deserialize)]
pub struct YarnFile {
    file_name: String,
    source: String,
    #[dependency]
    #[serde(skip)]
    lines: Handle<YscLines>,
    #[dependency]
    #[serde(skip)]
    metadata: Handle<YscMetadata>,
}

impl YarnFile {
    /// Returns the filename of the Yarn file.
    pub fn file_name(&self) -> &str {
        &self.file_name
    }

    /// Returns the content of the Yarn file.
    pub fn content(&self) -> &str {
        &self.source
    }

    /// Overrides the content of the Yarn file. Note that for Yarn files loaded
    /// with an [`AssetServer`], this will *not* change the file on disk.
    pub fn set_content(&mut self, content: String) -> &mut Self {
        self.source = content;
        self
    }
}

pub(crate) fn plugin(app: &mut App) {
    app.init_asset::<YarnFile>()
        .register_asset_reflect::<YarnFile>()
        .init_asset_loader::<YarnFileAssetLoader>();
}

#[derive(Debug, Default, TypePath)]
struct YarnFileAssetLoader;

impl AssetLoader for YarnFileAssetLoader {
    type Asset = YarnFile;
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

        let parent_folder = load_context.path().parent().unwrap();
        let file_name = load_context.path().path().to_owned();
        let file_name = file_name.file_name().unwrap().to_string_lossy();

        // must be precompiled -- -Lines.csv and -Metadata.csv must exist.
        let lines_name = file_name.replace(".yarn", "-Lines.csv");
        let lines_path = parent_folder.path().join(lines_name);
        let lines = load_context.load::<YscLines>(lines_path);

        let metadata_name = file_name.replace(".yarn", "-Metadata.csv");
        let metadata_path = parent_folder.path().join(metadata_name);
        let metadata = load_context.load::<YscMetadata>(metadata_path);

        let source = String::from_utf8(bytes)?;
        let file_name = load_context
            .path()
            .path()
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| anyhow::anyhow!("Yarn file name is missing or not valid UTF-8"))?
            .to_owned();

        Ok(YarnFile {
            file_name,
            source,
            lines,
            metadata,
        })
    }

    fn extensions(&self) -> &[&str] {
        &["yarn"]
    }
}
