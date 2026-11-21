use bevy::app::App;

pub mod yarnproject;

pub fn plugin(app: &mut App) {
    app.add_plugins(yarnproject::plugin);
}
