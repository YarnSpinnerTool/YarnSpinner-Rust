use bevy::prelude::*;
use bevy_yarnspinner::prelude::*;
use bevy_yarnspinner_example_dialogue_view::prelude::*;

/// The project this example runs. Loading a specific `.yarnproject` file keeps us
/// from loading every project in the assets folder. To load all projects under a
/// folder instead, use `YarnProjectSource::folder("dialogue")`. Note that
/// directory scanning does not work for wasm and android.
fn hello_world() -> YarnProjectSource {
    YarnProjectSource::file("dialogue/hello_world.yarnproject")
}

fn main() {
    let mut app = App::new();
    app.add_plugins((
        DefaultPlugins,
        // Register the Yarn Spinner plugin by adding a set of source files.
        YarnSpinnerPlugin::from_sources([hello_world()]),
        // Initialize the bundled example UI
        ExampleYarnSpinnerDialogueViewPlugin::new(),
    ))
    .add_systems(Startup, setup_camera)
    // Spawn the dialogue runner once the project has loaded. The condition stops
    // this from running again after the runner exists.
    .add_systems(
        Update,
        spawn_dialogue_runner.run_if(not(any_with_component::<DialogueRunner>)),
    )
    .run();
}

fn setup_camera(mut commands: Commands) {
    commands.spawn(Camera2d);
}

fn spawn_dialogue_runner(mut runners: DialogueRunners, projects: Res<YarnProjects>) -> Result {
    // Look up the handle of the project we loaded in `main`.
    let Some(project) = projects.get_handle(hello_world()) else {
        return Ok(());
    };
    // Wait until the project has finished loading. Errors if it failed to load.
    if runners.is_ready(project)? {
        // Spawn a dialogue runner and immediately start showing the dialogue to the player.
        runners.spawn_and_start(project, "HelloWorld")?;
    }
    Ok(())
}
