use bevy::app::App;

pub mod strings_file;
pub mod yarnproject;

pub fn plugin(app: &mut App) {
    app.add_plugins((yarnproject::plugin, strings_file::plugin));
}
