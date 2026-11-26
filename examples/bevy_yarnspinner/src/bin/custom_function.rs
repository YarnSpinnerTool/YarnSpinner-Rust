use bevy::prelude::*;
use bevy_yarnspinner::prelude::*;
use bevy_yarnspinner_example_dialogue_view::prelude::*;

// For comments about the setup, see hello_world.rs
fn custom_function() -> YarnProjectSource {
    YarnProjectSource::file("dialogue/custom_function.yarnproject")
}

fn main() {
    let mut app = App::new();
    app.add_plugins((
        DefaultPlugins,
        YarnSpinnerPlugin::from_sources([custom_function()]),
        ExampleYarnSpinnerDialogueViewPlugin::new(),
    ))
    .insert_resource(Counter(42))
    .add_systems(Startup, setup_camera)
    .add_systems(
        Update,
        spawn_dialogue_runner.run_if(not(any_with_component::<DialogueRunner>)),
    )
    .run();
}

#[derive(Resource)]
struct Counter(u32);

fn setup_camera(mut commands: Commands) {
    commands.spawn(Camera2d);
}

fn spawn_dialogue_runner(
    mut runners: DialogueRunners,
    projects: Res<YarnProjects>,
    mut commands: Commands,
) -> Result {
    let Some(project) = projects.get_handle(custom_function()) else {
        return Ok(());
    };
    if !runners.is_ready(project)? {
        return Ok(());
    }
    // Build the runner without spawning it, so we can configure it first.
    let Some(mut dialogue_runner) = runners.create(project) else {
        return Ok(());
    };
    // Add our custom function to the dialogue runner
    dialogue_runner.library_mut().add_function("pow", pow);
    dialogue_runner
        .library_mut()
        .add_function("get_counter", commands.register_system(get_counter));
    dialogue_runner
        .library_mut()
        .add_function("incr_counter", commands.register_system(incr_counter));
    dialogue_runner.try_start_node("CustomFunction")?;
    commands.spawn(dialogue_runner);
    Ok(())
}

fn pow(base: f32, exponent: f32) -> f32 {
    base.powf(exponent)
}

fn get_counter(counter: Res<Counter>) -> u32 {
    counter.0
}
fn incr_counter(In(n): In<u32>, mut counter: ResMut<Counter>) -> u32 {
    counter.0 += n;
    counter.0
}
