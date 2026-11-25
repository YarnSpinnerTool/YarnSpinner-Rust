use bevy::prelude::*;
use bevy_yarnspinner::prelude::*;
use bevy_yarnspinner_example_dialogue_view::prelude::*;

fn main() {
    let mut app = App::new();
    app.add_plugins((
        DefaultPlugins,
        // TODO: We have to specify the particular files here. That MUST be supported for wasm/android support,
        // and is convenient for the examples.
        // Register the Yarn Spinner plugin using its default settings, which will look for Yarn files in the "dialogue" folder.
        // If this app should support Wasm or Android, we cannot load files without specifying them, so use the following instead.
        // YarnSpinnerPlugin::with_yarn_source(YarnFileSource::file("dialogue/hello_world.yarn")),
        YarnSpinnerPlugin::new(),
        // Initialize the bundled example UI
        ExampleYarnSpinnerDialogueViewPlugin::new(),
    ))
    .add_systems(Startup, setup_camera)
    // Searches for any loaded [`YarnProject`] files
    .add_systems(Update, spawn_dialogue_runner)
    .run();
}

fn setup_camera(mut commands: Commands) {
    commands.spawn(Camera2d);
}

/// Iterate over all the YarnProject assets. In this case, we only have one, so
/// it's fine to spawn the dialogue runner immediately. In a real scenario you would likely
/// search for a particular asset ID and run that later, according to your needs. One
/// strategy would be to load this into a `CurrentYarnProject(Handle<YarnProject>)` resource.
pub fn spawn_dialogue_runner(
    messages: MessageReader<AssetEvent<YarnProject>>,
    projects: Res<Assets<YarnProject>>,
    mut commands: Commands,
    asset_server: AssetServer,
) {
    // Find the project once its been fully loaded.
    for msg in messages.read() {
        if matches!(msg, AssetEvent::Added { id }) {
            let project = projects.get(id).expect("loaded");
            // Create a dialogue runner from the project.
            let mut dialogue_runner = project.create_dialogue_runner(
                &mut commands,
                asset_server.clone(),
                asset_server.get_id_handle(id).expect("just loaded"),
            );
            // Immediately start showing the dialogue to the player
            dialogue_runner.start_node("HelloWorld");
            commands.spawn(dialogue_runner);
        }
    }
}
