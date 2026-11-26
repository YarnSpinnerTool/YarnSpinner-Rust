use bevy::prelude::*;
use bevy_yarnspinner::prelude::*;
use std::fs;
use std::path::Path;
use tempfile::tempdir;
use utils::prelude::*;

mod utils;

fn project_source() -> YarnProjectSource {
    YarnProjectSource::file("ysc/project.yarnproject")
}

fn copy_fixture_sources(dest: &Path) {
    let from = project_root_path().join("assets/ysc");
    let to = dest.join("ysc");
    fs::create_dir_all(&to).unwrap();
    for file in ["start.yarn", "shop.yarn", "project.yarnproject"] {
        fs::copy(from.join(file), to.join(file)).unwrap();
    }
}

fn owned_texts(project: &YarnProject) -> Vec<String> {
    let mut texts: Vec<_> = project.texts().map(|(_, text)| text.to_owned()).collect();
    texts.sort();
    texts
}

#[test]
fn loads_precompiled_project_without_ysc() {
    let dir = tempdir().unwrap();
    copy_fixture_sources(dir.path());

    let mut app = App::new();
    app.setup_default_plugins_for_path(dir.path())
        .insert_resource(YscSettings {
            ysc_path: "/definitely/not/ysc".into(),
        })
        .add_plugins(YarnSpinnerPlugin::from_sources([project_source()]))
        .add_systems(
            Update,
            |projects: Res<YarnProjects>,
             mut commands: Commands,
             project_assets: Res<Assets<YarnProject>>| {
                let handles = if let Some(status) = projects.get_status(project_source()) {
                    match status {
                        YarnSourceStatus::Loading => return,
                        YarnSourceStatus::Resolved(handles) => handles,
                        YarnSourceStatus::Failed(asset_load_error) => {
                            commands.write_message(AppExit::error());
                            error!("{asset_load_error}");
                            return;
                        }
                    }
                } else {
                    return;
                };

                let project = project_assets
                    .get(handles.first().expect("only one should be loaded"))
                    .expect("yarn project is ready for use");

                let texts = owned_texts(project);
                cmd_assert!(
                    commands,
                    texts
                        == [
                            "Go to the shop",
                            "Leave",
                            "Narrator: Welcome.",
                            "Shopkeeper: What'll it be?"
                        ],
                    "Wrong texts: {texts:?}"
                );
                let metadata = project.line_metadata(&LineId("line:shop_1".into()));
                cmd_assert!(
                    commands,
                    metadata == Some(&["line:shop_1".to_owned(), "mood:grumpy".to_owned()][..]),
                    "Wrong metadata: {metadata:?}"
                );
                commands.write_message(AppExit::Success);
            },
        );
    assert!(app.run().is_success());
}

#[test]
fn recompiles_project_when_a_source_changes() {
    let dir = tempdir().unwrap();
    copy_fixture_sources(dir.path());
    let start = dir.path().join("ysc/start.yarn");

    let mut app = App::new();
    app.setup_default_plugins_for_path_with_watching(dir.path(), true)
        .add_plugins(YarnSpinnerPlugin::from_sources([project_source()]))
        .add_systems(
            Update,
            move |projects: Res<YarnProjects>,
                  project_assets: Res<Assets<YarnProject>>,
                  mut edited: Local<bool>,
                  mut commands: Commands| {
                let handles = if let Some(status) = projects.get_status(project_source()) {
                    match status {
                        YarnSourceStatus::Loading => return,
                        YarnSourceStatus::Resolved(handles) => handles,
                        YarnSourceStatus::Failed(asset_load_error) => {
                            commands.write_message(AppExit::error());
                            error!("{asset_load_error}");
                            return;
                        }
                    }
                } else {
                    return;
                };

                let project = project_assets
                    .get(handles.first().expect("only one should be loaded"))
                    .expect("yarn project is ready for use");
                let texts = owned_texts(project);
                if !*edited {
                    cmd_assert!(
                        commands,
                        texts.contains(&"Narrator: Welcome.".to_owned()),
                        "Wrong initial texts: {texts:?}"
                    );
                    let source = fs::read_to_string(&start).unwrap();
                    fs::write(&start, source.replace("Welcome.", "Welcome back.")).unwrap();
                    *edited = true;
                } else if texts.contains(&"Narrator: Welcome back.".to_owned()) {
                    commands.write_message(AppExit::Success);
                }
            },
        );
    assert!(app.run().is_success());
}
