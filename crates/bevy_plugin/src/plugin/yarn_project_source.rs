//! Sources to load [`YarnProject`]s from, and the [`YarnProjects`] resource
//! mapping each requested source to the projects it resolved to.
//!
//! Sources passed to [`YarnSpinnerPlugin::with_projects`](crate::prelude::YarnSpinnerPlugin::with_projects)
//! are loaded into [`YarnProjects`] on startup.

use crate::prelude::*;
use bevy::asset::AssetPath;
#[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
use bevy::asset::{AssetLoadError, LoadState, LoadedFolder};
use bevy::platform::collections::HashMap;
#[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
use bevy::platform::collections::HashSet;
use bevy::prelude::*;
#[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
use std::sync::Arc;

pub(crate) fn plugin(app: &mut App) {
    app.init_resource::<YarnProjects>();
    #[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
    app.add_systems(PreUpdate, update_folder_sources);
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
    /// Loading a folder failed.
    #[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
    Failed(Arc<AssetLoadError>),
}

/// Maps each requested [`YarnProjectSource`] to the projects it resolved to.
/// Note: this keeps assets loaded. If you want to drop a yarnproject from the
/// asset cache, remove it here.
#[derive(Debug, Default, Resource)]
pub struct YarnProjects {
    sources: HashMap<YarnProjectSource, YarnSourceStatus>,
    /// Folder handles, kept so folders hot reload when their contents change.
    #[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
    folders: HashMap<YarnProjectSource, Handle<LoadedFolder>>,
}

impl YarnProjects {
    /// Loads the given sources. Handles and files resolve immediately. Folders
    /// resolve in a later frame, see [`SourceState::Loading`]. Does nothing for
    /// already loaded sources.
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
                YarnProjectSource::Folder(path) => {
                    let folder = asset_server.load_folder(path.clone());
                    self.folders.insert(source.clone(), folder);
                    YarnSourceStatus::Loading
                }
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
    /// `projects.handle(YarnProjectSource::file("dialogue/hello_world.yarnproject"))`.
    /// `None` unless the source resolved to exactly one project.
    pub fn asset_handle_from_source(
        &self,
        source: impl Into<YarnProjectSource>,
    ) -> Option<&Handle<YarnProject>> {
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
        let source = source.into();
        #[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
        self.folders.remove(&source);
        self.sources.remove(&source)
    }
}

/// Resolves folder sources once their [`LoadedFolder`] is available, and again
/// whenever a hot reload modifies it. Marks a folder source as failed if its
/// first load fails; a failed hot reload keeps the previous projects.
#[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
fn update_folder_sources(
    mut events: MessageReader<AssetEvent<LoadedFolder>>,
    folders: Res<Assets<LoadedFolder>>,
    asset_server: Res<AssetServer>,
    mut projects: ResMut<YarnProjects>,
) {
    let modified: HashSet<AssetId<LoadedFolder>> = events
        .read()
        .filter_map(|event| match event {
            AssetEvent::Modified { id } => Some(*id),
            _ => None,
        })
        .collect();

    let mut updates = Vec::new();
    for (source, handle) in &projects.folders {
        let is_loading = matches!(
            projects.sources.get(source),
            Some(YarnSourceStatus::Loading)
        );
        if !is_loading && !modified.contains(&handle.id()) {
            continue;
        }
        if let Some(folder) = folders.get(handle) {
            let handles: Vec<Handle<YarnProject>> = folder
                .handles
                .iter()
                .filter_map(|handle| handle.clone().try_typed().ok())
                .collect();
            if handles.is_empty() {
                warn!(
                    "No .yarnproject files found in {source:?}, so it won't provide any dialogue. \
                    Is it a folder?"
                );
            }
            updates.push((source.clone(), YarnSourceStatus::Resolved(handles)));
        } else if is_loading && let LoadState::Failed(error) = asset_server.load_state(handle) {
            error!("Failed to load yarn projects from {source:?}: {error}");
            updates.push((source.clone(), YarnSourceStatus::Failed(error)));
        }
    }
    // Only touch the resource (and trigger change detection) when something resolved.
    if !updates.is_empty() {
        projects.sources.extend(updates);
    }
}
