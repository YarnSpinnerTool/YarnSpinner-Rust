//! Backend-agnostic part of loading a Yarn project: turns a [`LoadYarnProjectEvent`]
//! into loaded [`YarnFile`] handles. The backends in [`super::backend`] take it from there
//! and insert the [`YarnProject`].

use crate::prelude::*;
use crate::project::{CompilationSystemSet, LoadYarnProjectEvent, WatchingForChanges};
use anyhow::bail;
use bevy::platform::collections::HashSet;
use bevy::prelude::*;
use std::fmt::Debug;

/// Ordering inside [`CompilationSystemSet`].
#[derive(Debug, Clone, Copy, Hash, Eq, PartialEq, SystemSet)]
pub(crate) enum CompilationStep {
    /// Shared: event -> [`YarnFilesBeingLoaded`].
    Queue,
    /// Backend-specific: [`YarnFilesBeingLoaded`] -> [`YarnProject`], and recompilation.
    Compile,
    /// Shared: cleanup.
    Cleanup,
}

pub(crate) fn plugin(app: &mut App) {
    app.init_resource::<YarnFilesBeingLoaded>()
        .configure_sets(
            Update,
            (
                CompilationStep::Queue,
                CompilationStep::Compile,
                CompilationStep::Cleanup,
            )
                .chain()
                .in_set(CompilationSystemSet)
                .in_set(YarnSpinnerSystemSet),
        )
        .add_systems(
            Update,
            (
                (load_project.pipe(panic_on_err),)
                    .chain()
                    .in_set(CompilationStep::Queue),
                clear_temp_yarn_project
                    .run_if(resource_added::<YarnProject>)
                    .in_set(CompilationStep::Cleanup),
            ),
        );
}

#[derive(Debug, Resource)]
pub(crate) struct YarnProjectConfigToLoad {
    pub(crate) localizations: Option<Option<Localizations>>,
    pub(crate) watching_for_changes: bool,
    pub(crate) yarnproject: Option<bevy::asset::AssetPath<'static>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Resource, Reflect)]
#[reflect(Debug, Resource, Default, PartialEq)]
pub(crate) struct YarnFilesBeingLoaded(pub(crate) HashSet<Handle<YarnFile>>);

fn load_project(
    mut commands: Commands,
    mut events: ResMut<Messages<LoadYarnProjectEvent>>,
    is_watching_for_changes: Res<WatchingForChanges>,
    mut already_loaded: Local<bool>,
) -> SystemResult {
    for event in events.drain() {
        if *already_loaded {
            bail!(
                "Yarn project already loaded. Sending multiple LoadYarnProjectEvent is not allowed."
            );
        }
        commands.insert_resource(YarnProjectConfigToLoad {
            localizations: Some(event.localizations),
            watching_for_changes: is_watching_for_changes.0,
            yarnproject: event.yarnproject,
        });
        *already_loaded = true;
    }
    Ok(())
}

fn clear_temp_yarn_project(mut commands: Commands) {
    // Done here instead of `compile_loaded_yarn_files` so that systems can access the global resources during the same frame
    commands.remove_resource::<YarnProjectConfigToLoad>();
}
