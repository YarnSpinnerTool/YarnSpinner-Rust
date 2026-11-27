//! Sources to load [`YarnProject`]s from, and the [`YarnProjects`] resource
//! mapping each requested source to the projects it resolved to.
//!
//! Sources passed to [`YarnSpinnerPlugin::from_sources`](crate::prelude::YarnSpinnerPlugin::from_sources)
//! are loaded into [`YarnProjects`] on startup.

use crate::prelude::*;
#[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
use bevy::asset::AssetLoadError;
use bevy::asset::AssetPath;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
#[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
use bevy::tasks::{IoTaskPool, Task, TaskPool, futures::check_ready, futures_lite::StreamExt};
#[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
use std::sync::Arc;

pub(crate) fn plugin(app: &mut App) {
    app.init_resource::<YarnProjects>();
    #[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
    app.init_resource::<FolderScans>()
        .add_systems(PreUpdate, update_folder_sources);
}

/// Possible sources to load [`YarnProject`]s from.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum YarnProjectSource {
    /// A [`YarnProject`] that is already present in the asset server, addressed by its [`Handle`].
    Handle(Handle<YarnProject>),
    /// A `.yarnproject` file, loaded into the [`AssetServer`].
    /// Use [`YarnProjectSource::file`] for convenience.
    File(AssetPath<'static>),
    /// A folder, searched recursively for `.yarnproject` files, which are all loaded
    /// into the [`AssetServer`]. Use [`YarnProjectSource::folder`] for convenience.
    ///
    /// Not supported on Wasm and Android because their asset readers can't list folders.
    #[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
    Folder(AssetPath<'static>),
}

impl From<Handle<YarnProject>> for YarnProjectSource {
    fn from(handle: Handle<YarnProject>) -> Self {
        Self::Handle(handle)
    }
}

impl YarnProjectSource {
    // NOTE: functions in this impl block can't be const because AssetPath does
    // not have const functions. So we have to define e.g.
    // `fn hello_world() -> YarnProjectSource` instead of
    // `const HELLO_WORLD_SRC: YarnProjectSource = YarnProjectSource::file("hello_world.yarnproject")`

    /// Convenience function to create a [`YarnProjectSource::File`] from a path.
    pub fn file(path: impl Into<AssetPath<'static>>) -> Self {
        Self::File(path.into())
    }

    /// Convenience function to create a [`YarnProjectSource::Folder`] from a path.
    #[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
    pub fn folder(path: impl Into<AssetPath<'static>>) -> Self {
        Self::Folder(path.into())
    }
}

/// How far a loaded [`YarnProjectSource`] has resolved.
#[derive(Debug, Clone)]
pub enum YarnSourceStatus {
    /// A folder that is still being listed and loaded.
    #[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
    Loading,
    /// The projects this source resolved to. They may still be loading; check with
    /// [`DialogueRunners::is_ready`]. Empty if a folder had no projects.
    Resolved(Vec<Handle<YarnProject>>),
    /// Listing a folder failed.
    #[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
    Failed(Arc<AssetLoadError>),
}

/// Maps each requested [`YarnProjectSource`] to the projects it resolved to.
/// Note: this keeps assets loaded. If you want to drop a yarnproject from the
/// asset cache, remove it here.
#[derive(Debug, Default, Resource)]
pub struct YarnProjects {
    sources: HashMap<YarnProjectSource, YarnSourceStatus>,
}

/// Folder sources currently being searched for `.yarnproject` files.
#[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
#[derive(Debug, Default, Resource)]
struct FolderScans(
    HashMap<YarnProjectSource, Task<Result<Vec<AssetPath<'static>>, AssetLoadError>>>,
);

impl YarnProjects {
    /// Loads the given sources. Handles and files resolve immediately. Folders are
    /// [`YarnSourceStatus::Loading`] until a later frame. Does nothing for already
    /// loaded sources.
    pub fn load(
        &mut self,
        asset_server: &AssetServer,
        sources: impl IntoIterator<Item = impl Into<YarnProjectSource>>,
    ) {
        for source in sources {
            let source = source.into();
            if self.sources.contains_key(&source) {
                continue;
            }
            let state = match &source {
                YarnProjectSource::Handle(handle) => {
                    YarnSourceStatus::Resolved(vec![handle.clone()])
                }
                YarnProjectSource::File(path) => {
                    YarnSourceStatus::Resolved(vec![asset_server.load(path.clone())])
                }
                #[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
                // Scanned by `update_folder_sources`.
                YarnProjectSource::Folder(_) => YarnSourceStatus::Loading,
            };
            self.sources.insert(source, state);
        }
    }

    /// The state of a source, or `None` if it was never loaded.
    pub fn get_status(&self, source: impl Into<YarnProjectSource>) -> Option<&YarnSourceStatus> {
        self.sources.get(&source.into())
    }

    /// Every requested source with its current state, including loading and failed ones.
    pub fn statuses(&self) -> impl Iterator<Item = (&YarnProjectSource, &YarnSourceStatus)> {
        self.sources.iter()
    }

    /// The projects a source resolved to. `None` if it was never loaded, is still
    /// loading, or failed.
    pub fn handles(&self, source: impl Into<YarnProjectSource>) -> Option<&[Handle<YarnProject>]> {
        match self.get_status(source)? {
            YarnSourceStatus::Resolved(handles) => Some(handles),
            #[allow(unreachable_patterns, reason = "conditional compilation")]
            _ => None,
        }
    }

    /// Shortcut for the handle of a file or handle source, e.g.
    /// `projects.get_handle(YarnProjectSource::file("dialogue/hello_world.yarnproject"))`.
    /// `None` unless the source resolved to exactly one project.
    pub fn get_handle(&self, source: impl Into<YarnProjectSource>) -> Option<&Handle<YarnProject>> {
        match self.handles(source)? {
            [handle] => Some(handle),
            _ => None,
        }
    }

    /// All resolved projects, with the source each came from. A project reachable
    /// from several sources (a file inside a loaded folder) appears once per source.
    pub fn iter(&self) -> impl Iterator<Item = (&YarnProjectSource, &Handle<YarnProject>)> {
        self.sources.iter().flat_map(|(source, state)| {
            let handles = match state {
                YarnSourceStatus::Resolved(handles) => handles.as_slice(),
                #[allow(unreachable_patterns, reason = "conditional compilation")]
                _ => &[],
            };
            handles.iter().map(move |handle| (source, handle))
        })
    }

    /// Forgets a source and drops its handles. Its projects unload once nothing
    /// else (e.g. a `DialogueRunner`) holds them.
    pub fn unload(&mut self, source: impl Into<YarnProjectSource>) -> Option<YarnSourceStatus> {
        self.sources.remove(&source.into())
    }
}

/// Recursively lists `folder` and returns the asset paths of all `.yarnproject` files in it.
#[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
async fn find_yarn_projects(
    asset_server: AssetServer,
    folder: AssetPath<'static>,
) -> Result<Vec<AssetPath<'static>>, AssetLoadError> {
    let source_id = folder.source().clone_owned();
    let reader = asset_server.get_source(source_id.clone())?.reader();
    let mut found = Vec::new();
    let mut stack = vec![folder.path().to_path_buf()];
    while let Some(dir) = stack.pop() {
        let mut entries = reader.read_directory(&dir).await?;
        while let Some(path) = entries.next().await {
            if reader.is_directory(&path).await? {
                stack.push(path);
            } else if path.extension().is_some_and(|ext| ext == "yarnproject") {
                found.push(AssetPath::from(path).with_source(source_id.clone()));
            }
        }
    }
    found.sort_by(|a, b| a.path().cmp(b.path()));
    Ok(found)
}

// note: bevy's LoadFolder assumes everything in said folder is an asset.
// that doesn't work for us so we scan manually instead.
#[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
fn update_folder_sources(
    asset_server: Res<AssetServer>,
    mut scans: ResMut<FolderScans>,
    mut projects: ResMut<YarnProjects>,
) {
    for (source, status) in &projects.sources {
        if let (YarnProjectSource::Folder(path), YarnSourceStatus::Loading) = (source, status)
            && !scans.0.contains_key(source)
        {
            let scan = IoTaskPool::get_or_init(TaskPool::new)
                .spawn(find_yarn_projects(asset_server.clone(), path.clone()));
            scans.0.insert(source.clone(), scan);
        }
    }

    let mut resolved = Vec::new();
    scans.0.retain(|source, scan| {
        if !matches!(
            projects.sources.get(source),
            Some(YarnSourceStatus::Loading)
        ) {
            return false;
        }
        let Some(result) = check_ready(scan) else {
            return true;
        };
        let status = match result {
            Ok(paths) => {
                if paths.is_empty() {
                    warn!("No .yarnproject files found in {source:?}");
                }
                YarnSourceStatus::Resolved(
                    paths.into_iter().map(|p| asset_server.load(p)).collect(),
                )
            }
            Err(error) => {
                error!("Failed to list yarn projects in {source:?}: {error}");
                YarnSourceStatus::Failed(Arc::new(error))
            }
        };
        resolved.push((source.clone(), status));
        false
    });
    // Only touch `YarnProjects` (and trigger change detection) when something resolved.
    if !resolved.is_empty() {
        projects.sources.extend(resolved);
    }
}
