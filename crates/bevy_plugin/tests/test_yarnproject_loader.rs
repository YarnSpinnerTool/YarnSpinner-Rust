use bevy::prelude::*;
use bevy_yarnspinner::prelude::*;
use utils::prelude::*;

mod utils;

fn source() -> YarnProjectSource {
    YarnProjectSource::file("lines/lines.yarnproject")
}

#[test]
fn loads_yarnproject_as_asset() {
    let mut app = App::new();
    app.setup_default_plugins()
        .add_plugins(YarnSpinnerPlugin::from_sources([source()]))
        .add_systems(Update, check_project);
    assert!(app.run().is_success());
}

fn check_project(
    asset_server: Res<AssetServer>,
    project_files: Res<Assets<YarnProject>>,
    projects: Res<YarnProjects>,
    mut commands: Commands,
) {
    let handle = projects.asset_handle_from_source(source()).unwrap();
    let state = asset_server.load_state(handle);
    if state.is_loading() {
        return;
    }
    cmd_assert!(commands, state.is_loaded(), "Failed to load: {state:?}");
    let project = project_files.get(handle).unwrap().project();
    cmd_assert!(
        commands,
        project.project_file_version == CURRENT_PROJECT_FILE_VERSION,
        "Wrong project file version"
    );
    cmd_assert!(
        commands,
        project.source_file_patterns == ["**/*.yarn"],
        "Wrong source patterns"
    );
    cmd_assert!(
        commands,
        project.base_language == "en",
        "Wrong base language"
    );

    commands.write_message(AppExit::Success);
}
