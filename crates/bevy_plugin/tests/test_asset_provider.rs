#![cfg(feature = "audio_assets")]
use anyhow::Result;
use bevy::prelude::*;
use bevy_yarnspinner::prelude::*;
use utils::prelude::*;

mod utils;

/// Spawns a runner with an [`AudioAssetProvider`] for `project`, set to `asset_language` if given,
/// and waits until its lines and assets are available.
fn setup_runner(app: &mut App, project: &str, asset_language: Option<&str>) {
    app.setup_default_plugins()
        .add_plugins(YarnSpinnerPlugin::from_sources([YarnProjectSource::file(
            project.to_owned(),
        )]));
    let mut dialogue_runner = app
        .load_project_and_get_dialogue_builder()
        .add_asset_provider(AudioAssetProvider::new())
        .build();
    if let Some(language) = asset_language {
        dialogue_runner.set_asset_language(language);
    }
    dialogue_runner.start_node("Start");
    app.world_mut().spawn(dialogue_runner);
    app.load_lines();
}

fn asset_path(app: &App, handle: Handle<AudioSource>) -> String {
    let asset_server = app.world().resource::<AssetServer>();
    // Note that this does not contain backslashes on Windows
    asset_server
        .get_path(handle.id())
        .unwrap()
        .path()
        .to_str()
        .unwrap()
        .to_owned()
}

#[test]
fn has_no_assets_without_assets_folder() {
    let mut app = App::new();
    setup_runner(&mut app, "lines/lines.yarnproject", None);

    let assets = app.dialogue_runner().get_assets_for_id("line:9");
    assert!(assets.is_empty());
}

#[test]
fn does_not_load_invalid_asset_id() {
    let mut app = App::new();
    setup_runner(
        &mut app,
        "lines_with_ids/lines_with_ids.yarnproject",
        Some("en"),
    );

    let assets = app.dialogue_runner().get_assets_for_id("line:99");
    assert!(assets.is_empty());
}

#[test]
fn loads_asset_from_base_language_localization() -> Result<()> {
    let mut app = App::new();
    setup_runner(&mut app, "lines_with_ids/lines_with_ids.yarnproject", None);

    let assets = app.dialogue_runner().get_assets_for_id("line:9");
    assert_eq!(1, assets.len());
    let asset: Handle<AudioSource> = assets.get_handle().unwrap();
    assert_eq!("dialogue/en-US/9.ogg", asset_path(&app, asset));
    Ok(())
}

#[test]
fn loads_asset_from_translated_localization() -> Result<()> {
    let mut app = App::new();
    setup_runner(
        &mut app,
        "lines_with_ids/lines_with_ids.yarnproject",
        Some("de-CH"),
    );

    let assets = app.dialogue_runner().get_assets_for_id("line:10");
    assert_eq!(1, assets.len());
    let asset: Handle<AudioSource> = assets.get_handle().unwrap();
    assert_eq!("dialogue/de-CH/10.ogg", asset_path(&app, asset));
    Ok(())
}

#[test]
#[should_panic]
fn panics_on_invalid_language() {
    let mut app = App::new();
    setup_runner(
        &mut app,
        "lines_with_ids/lines_with_ids.yarnproject",
        Some("fr-FR"),
    );
}

#[test]
fn does_not_load_asset_with_invalid_type() {
    let mut app = App::new();
    setup_runner(
        &mut app,
        "lines_with_ids/lines_with_ids.yarnproject",
        Some("en"),
    );

    let assets = app.dialogue_runner().get_assets_for_id("line:9");
    assert_eq!(1, assets.len());
    let asset: Option<Handle<YarnProject>> = assets.get_handle();
    assert!(asset.is_none());
}
