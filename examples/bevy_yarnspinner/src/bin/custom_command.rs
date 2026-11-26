use bevy::prelude::*;
use bevy_yarnspinner::prelude::*;
use bevy_yarnspinner_example_dialogue_view::prelude::*;

// For comments about the setup, see hello_world.rs
fn custom_command() -> YarnProjectSource {
    YarnProjectSource::file("dialogue/custom_command.yarnproject")
}

fn main() {
    let mut app = App::new();
    app.add_plugins((
        DefaultPlugins,
        YarnSpinnerPlugin::from_sources([custom_command()]),
        ExampleYarnSpinnerDialogueViewPlugin::new(),
    ))
    .add_systems(Startup, setup_camera)
    .add_systems(
        Update,
        spawn_dialogue_runner.run_if(not(any_with_component::<DialogueRunner>)),
    )
    .run();
}

fn setup_camera(mut commands: Commands) {
    commands.spawn(Camera2d);
}

fn spawn_dialogue_runner(
    mut runners: DialogueRunners,
    projects: Res<YarnProjects>,
    mut commands: Commands,
) -> Result {
    let Some(project) = projects.get_handle(custom_command()) else {
        return Ok(());
    };
    if !runners.is_ready(project)? {
        return Ok(());
    }
    // Build the runner without spawning it, so we can configure it first.
    let Some(mut dialogue_runner) = runners.create(project) else {
        return Ok(());
    };
    // Add our custom commands to the dialogue runner
    dialogue_runner
        .commands_mut()
        .add_command("insert_resource", commands.register_system(insert_resource))
        .add_command("update_resource", commands.register_system(update_resource))
        .add_command("read_resource", commands.register_system(read_resource));
    dialogue_runner.try_start_node("CustomCommand")?;
    commands.spawn(dialogue_runner);
    Ok(())
}

#[derive(Resource)]
struct SomethingAddedByYarnSpinner {
    name: String,
    age: f32,
}

// Commands are valid Bevy systems with inputs (and optional outputs).
// The `In` param will determine the Yarn signature. This function can thus be called like
// `<<insert_resource "Bob" 42>>` in Yarn.
fn insert_resource(In((name, age)): In<(String, f32)>, mut commands: Commands) {
    commands.insert_resource(SomethingAddedByYarnSpinner { name, age });
}

// Commands with no inputs have the unit type (`()`) as their input.
// This function can thus be called like `<<read_resource>>` in Yarn.
fn read_resource(_: In<()>, previously_added_resource: Res<SomethingAddedByYarnSpinner>) {
    println!(
        "{} is {} years old",
        previously_added_resource.name, previously_added_resource.age
    );
}

// Commands may also take arguments as `Option<_>` which allows commands with optional arguments.
// This function can be called either like:
//     `<<update_resource "Bob">>`
// or
//     `<<update_resource "Bob" 42>>`
fn update_resource(
    In((name, age)): In<(String, Option<f32>)>,
    mut resource: ResMut<SomethingAddedByYarnSpinner>,
) {
    resource.name = name;
    if let Some(age) = age {
        resource.age = age;
    }
}
