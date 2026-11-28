//! # Bevy Yarn Spinner
//!
//! This is the Bevy integration for Yarn Spinner, the friendly dialogue creation tool for Rust.
//! It allows you to easily create dialogue systems in your game.
//!
//! ## Usage
//!
//! The main types you will interact with are:
//! - [`YarnSpinnerPlugin`]: The plugin registering all systems and types.
//! - [`YarnProject`]: An [`Asset`](bevy::asset::Asset) loaded from a `.yarnproject` file, containing the compiled Yarn project.
//! - [`YarnProjects`]: A [`Resource`](bevy::prelude::Resource) mapping each [`YarnProjectSource`] you loaded to its [`YarnProject`] handles.
//! - [`DialogueRunners`]: A [`SystemParam`](bevy::ecs::system::SystemParam) to create, find and control [`DialogueRunner`]s.
//! - [`DialogueRunner`]: The [`Component`](bevy::prelude::Component) running through the Yarn files and sending events for things you should draw on the screen.
//!
//! ## Dialogue Views
//!
//! The dialogue runner itself does not draw anything to the screen, it only tells you what content to present.
//! Any plugin that handles the actual drawing is called a *dialogue view*. We provide an [example dialogue view](https://crates.io/crates/bevy_yarnspinner_example_dialogue_view)
//! that you can use to explore the features of Yarn Spinner and get started quickly.
//!
//! Specifically, a dialogue view is required to do the following things
//! - Handle the [`PresentLine`](crate::events::PresentLine) event and draw the line to the screen.
//! - Handle the [`PresentOptions`](crate::events::PresentOptions) event and draw the options to the screen.
//! - Call [`DialogueRunners::continue_dialogue`](crate::prelude::DialogueRunners::continue_dialogue) when the user wishes to continue the dialogue.
//! - Pass a user's option selection to the right dialogue runner via [`DialogueRunners::select_option`](crate::prelude::DialogueRunners::select_option).
//!
//! See the documentation for the [`events`] module for additional optional events that may be handled
//!
//! Note that while [`DialogueRunner`]s are set up in such a way that you can have multiple instances running in parallel (such as for split-screen co-op),
//! a general-purpose dialogue view is not required to support this use-case, as every game that does this will have its own way of wanting to deal with this.
//! In particular, the [example dialogue view](https://crates.io/crates/bevy_yarnspinner_example_dialogue_view) only supports a single [`DialogueRunner`].
//!
//! ## Demo
//!
//! You can play the [Yarn Spinner for Rust Demo](https://janhohenheim.itch.io/yarnspinner-rust-demo) in your browser to see the aforementioned example dialogue view in action.
//! Additionally, there are [many examples](https://github.com/YarnSpinnerTool/YarnSpinner-Rust/tree/main/examples/bevy_yarnspinner/src/bin) that you can check out.
//!
//! ## Example
//!
//! The main workflow is as follows:
//! - Register the [`YarnSpinnerPlugin`] with the [`YarnProjectSource`]s to load.
//! - Look up a project's handle in [`YarnProjects`].
//! - Once [`DialogueRunners::is_ready`] returns `true`, spawn a [`DialogueRunner`] for it with [`DialogueRunners`].
//!
//! The following example is adapted from the [hello world
//! example](https://github.com/YarnSpinnerTool/YarnSpinner-Rust/blob/main/examples/bevy_yarnspinner/src/bin/hello_world.rs).
//! It needs a Yarn file and a `.yarnproject` file that includes it. You can
//! create the project file with `ysc create-proj`, using
//! [ysc](https://github.com/YarnSpinnerTool/YarnSpinner-Console), the
//! command-line YarnSpinner program.
//!
//! ```text
//! # assets/dialogue/hello_world.yarn
//! title: Start
//! ---
//! Hello world!
//! ===
//! ```
//!
//! `assets/dialogue/hello_world.yarnproject`
//! ```json
//! {
//!   "projectFileVersion": 2,
//!   "sourceFiles": ["hello_world.yarn"],
//!   "excludeFiles": [],
//!   "localisation": {},
//!   "baseLanguage": "en",
//!   "compilerOptions": {}
//! }
//! ```
//!
//! The plugin loads the files `ysc` compiles from the project, so compile it
//! ahead of time with a `build.rs` script that calls
//! `yarnspinner_build_scripts::precompile_yarn`. Alternatively, enable Bevy's
//! `file_watcher` feature, which makes the plugin run `ysc` itself when the
//! project loads or changes. `ysc` compilation does not work on wasm or
//! android.
//!
//! ```no_run
//! // src/main.rs
//! use bevy::prelude::*;
//! use bevy_yarnspinner::prelude::*;
//! // Use the example dialogue view to see the dialogue in action. Requires the `bevy_yarnspinner_example_dialogue_view` crate.
//! // use bevy_yarnspinner_example_dialogue_view::prelude::*;
//!
//! fn main() {
//!     let mut app = App::new();
//!     app.add_plugins((
//!         DefaultPlugins,
//!         // Yarn Spinner loads projects through the asset server, so it must come after `AssetPlugin`.
//!         YarnSpinnerPlugin::from_sources([ hello_world() ]),
//!         // Initialize the bundled example UI. Requires the `bevy_yarnspinner_example_dialogue_view` crate.
//!         // ExampleYarnSpinnerDialogueViewPlugin::new(),
//!     ))
//!     .add_systems(Startup, setup_camera)
//!     // Spawn the dialogue once the project has loaded
//!     .add_systems(
//!         Update,
//!         spawn_dialogue_runner.run_if(not(any_with_component::<DialogueRunner>)),
//!     )
//!     .run();
//! }
//!
//! /// Returns a [`YarnProjectSource`]. This pattern is similar to defining a constant,
//! /// e.g. `const HELLO_YARNPROJECT: YarnProjectSource`, but works around
//! /// the inner `AssetPath`'s non-const constructors.
//! fn hello_world() -> YarnProjectSource {
//!     YarnProjectSource::file("dialogue/hello_world.yarnproject")
//! }
//!
//! fn setup_camera(mut commands: Commands) {
//!     commands.spawn(Camera2d::default());
//! }
//!
//! fn spawn_dialogue_runner(mut runners: DialogueRunners, projects: Res<YarnProjects>) -> Result {
//!     let Some(project) = projects.get_handle(hello_world()) else {
//!         return Ok(());
//!     };
//!     if runners.is_ready(project)? {
//!         // Start the dialogue at the node with the title "Start"
//!         runners.spawn_and_start(project, "Start")?;
//!     }
//!     Ok(())
//! }
//! ```
//!
//! [`DialogueRunner`]: crate::prelude::DialogueRunner
//! [`DialogueRunners`]: crate::prelude::DialogueRunners
//! [`DialogueRunners::is_ready`]: crate::prelude::DialogueRunners::is_ready
//! [`YarnProjects`]: crate::prelude::YarnProjects
//! [`YarnProjectSource`]: crate::prelude::YarnProjectSource
//! [`YarnProject`]: crate::prelude::YarnProject
//! [`YarnSpinnerPlugin`]: crate::prelude::YarnSpinnerPlugin

#![allow(clippy::too_many_arguments, clippy::type_complexity)]
#![warn(missing_docs, missing_debug_implementations)]

mod assets;
mod commands;
mod dialogue_runner;
mod fmt_utils;
mod line_provider;
mod localizations;
mod plugin;
mod utils;
mod ysc;
pub use anyhow::{Error, Result};

pub mod default_impl {
    //! Default implementations for Yarn Spinner traits.
    #[cfg(feature = "audio_assets")]
    pub use crate::line_provider::AudioAssetProvider;
    pub use crate::line_provider::{
        FileExtensionAssetProvider, StringsFileTextProvider, file_extensions,
    };
    pub use yarnspinner::runtime::{MemoryVariableStorage, StringTableTextProvider};
}

pub mod events {
    //! Events that are sent by the [`DialogueRunner`](crate::prelude::DialogueRunner). A dialogue view is expected to at least handle [`PresentLine`] event and [`PresentOptions`] event.
    pub use crate::dialogue_runner::{
        DialogueCompleted, DialogueStarted, ExecuteCommand, LineHints, NodeCompleted, NodeStarted,
        PresentLine, PresentOptions,
    };
}

pub mod prelude {
    //! Everything you need to get started using Yarn Spinner.

    #[cfg(feature = "audio_assets")]
    pub use crate::default_impl::AudioAssetProvider;
    pub(crate) use crate::utils::*;
    pub use crate::{
        assets::yarnproject::YarnProject,
        commands::{YarnCommand, YarnCommands},
        default_impl::FileExtensionAssetProvider,
        dialogue_runner::{
            DialogueOption, DialogueRunner, DialogueRunnerBuilder, DialogueRunners,
            DialogueRunnersError, LocalizedLine,
        },
        line_provider::{AssetProvider, LineAssets, TextProvider},
        localizations::{Localization, Localizations},
        plugin::{
            YarnProjectSource, YarnProjects, YarnSourceStatus, YarnSpinnerPlugin,
            YarnSpinnerSystemSet,
        },
        ysc::YscSettings,
    };
    pub(crate) use anyhow::Error;
    pub(crate) use serde::{Deserialize, Serialize};
    pub use yarnspinner::core::{
        CURRENT_PROJECT_FILE_VERSION, CompiledProject, MetadataLine, Project,
        SUPPORTED_YSC_VERSION, YscLine,
    };
    pub(crate) use yarnspinner::prelude::*;
    pub use yarnspinner::prelude::{
        IntoYarnValueFromNonYarnValue, LineId, MarkupAttribute, MarkupValue, OptionId,
        VariableStorage, YarnFn, YarnLibrary, YarnValue,
    };
    pub use yarnspinner::runtime::VariableStorageError;
    pub(crate) type SystemResult = anyhow::Result<()>;
    pub(crate) use yarnspinner_internal_shared::prelude::*;
}

pub use crate::commands::{TaskFinishedIndicator, UntypedYarnCommand};
pub use crate::dialogue_runner::{InnerDialogue, InnerDialogueMut};
pub use yarnspinner::core::{UntypedYarnFn, yarn_fn_type};
pub use yarnspinner::prelude::{
    TextProvider as UnderlyingTextProvider, YarnAnalysisContext,
    YarnCommand as UnderlyingYarnCommand, YarnLine as UnderlyingYarnLine,
};
