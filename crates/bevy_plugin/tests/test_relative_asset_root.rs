#![cfg(not(any(target_arch = "wasm32", target_os = "android")))]
use bevy::prelude::*;
use bevy_yarnspinner::prelude::*;
use utils::prelude::*;

mod utils;

#[test]
fn loads_folder_with_relative_asset_root() {
    // SAFETY: this binary has a single test, so no other thread reads the environment.
    unsafe { std::env::set_var("BEVY_ASSET_ROOT", "./") };
    let mut app = App::new();
    app.setup_default_plugins_for_path("assets")
        .add_plugins(YarnSpinnerPlugin::with_projects([
            YarnProjectSource::folder("folder"),
        ]));

    // Fails unless the folder resolved to exactly one project.
    let project = app.load_project();
    assert!(project.node_headers("Start").is_some());
}
