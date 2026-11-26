use bevy::prelude::*;
use bevy_yarnspinner::prelude::*;
use bevy_yarnspinner_example_dialogue_view::prelude::*;

// For comments about the setup, see hello_world.rs
fn access_variables() -> YarnProjectSource {
    YarnProjectSource::file("dialogue/access_variables.yarnproject")
}

fn main() {
    let mut app = App::new();
    app.add_plugins((
        DefaultPlugins,
        YarnSpinnerPlugin::from_sources([access_variables()]),
        ExampleYarnSpinnerDialogueViewPlugin::new(),
    ))
    .add_systems(Startup, setup_camera)
    .add_systems(
        Update,
        (
            spawn_dialogue_runner.run_if(not(any_with_component::<DialogueRunner>)),
            print_yarn_variable.run_if(any_with_component::<DialogueRunner>),
        ),
    )
    .run();
}

fn setup_camera(mut commands: Commands) {
    commands.spawn(Camera2d);
}

fn spawn_dialogue_runner(mut runners: DialogueRunners, projects: Res<YarnProjects>) -> Result {
    let Some(project) = projects.get_handle(access_variables()) else {
        return Ok(());
    };
    if runners.is_ready(project)? {
        runners.spawn_and_start(project, "AccessVariables")?;
    }
    Ok(())
}

fn print_yarn_variable(runners: DialogueRunners) {
    // Read a variable from every runner's variable storage.
    for (entity, _) in runners.iter() {
        if let Ok(value) = runners.variable(entity, "$foo") {
            println!("foo: {value}");
        }
    }
}
