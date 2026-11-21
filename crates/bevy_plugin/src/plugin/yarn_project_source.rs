use crate::prelude::*;
use bevy::prelude::*;

use std::path::PathBuf;

/// A source for the YarnProjects.
#[derive(Debug, Reflect, PartialEq, Eq, Hash, Clone)]
pub enum YarnProjectSource {
    /// A [`YarnProjectFile`] that is already present in the asset server.
    Handle(Handle<YarnProject>),
    /// A [`YarnProjectFile`] in the `assets` folder which will be loaded into the [`AssetServer`].
    File(PathBuf),
    // todo: support folder when implementing multiple project files
}

impl From<Handle<YarnProject>> for YarnProjectSource {
    fn from(value: Handle<YarnProject>) -> Self {
        Self::Handle(value)
    }
}

impl YarnProjectSource {
    /// Convenience function to create a [`YarnProjectSource::File`]
    pub fn file(path: impl Into<PathBuf>) -> Self {
        Self::File(path.into())
    }

    pub(crate) fn load(&self, asset_server: &AssetServer) -> Handle<YarnProject> {
        match self {
            YarnProjectSource::Handle(handle) => handle.clone(),
            YarnProjectSource::File(path) => asset_server.load(path.to_string_lossy().into_owned()),
        }
    }
}
