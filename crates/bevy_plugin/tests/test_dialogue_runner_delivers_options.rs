use anyhow::Result;
use bevy::prelude::*;
use bevy_yarnspinner::{events::*, prelude::*};
use std::fs;
use tempfile::tempdir;
use utils::prelude::*;

mod utils;

#[test]
fn errs_on_selection_without_start() -> Result<()> {
    let mut app = App::new();
    app.setup_dialogue_runner()
        .select_option(OptionId(0))
        .unwrap_err();

    Ok(())
}

#[test]
fn delivers_option_set() -> Result<()> {
    let mut app = App::new();
    app.setup_dialogue_runner().start_node("Start");
    app.continue_dialogue_and_update_n_times(3);
    app.dialogue_runner_mut().continue_in_next_update();

    assert_events!(app contains [
        PresentLine (n = 0),
        PresentOptions with |event| event.options.len() == 2 && event.options.iter().all(|o| o.is_available),
    ]);

    Ok(())
}

#[test]
fn errs_on_unexpected_selection_timing() -> Result<()> {
    let mut app = App::new();
    app.setup_dialogue_runner().start_node("Start");
    app.continue_dialogue_and_update_n_times(3);
    app.dialogue_runner_mut()
        .select_option(OptionId(0))
        .unwrap_err();

    Ok(())
}
#[test]
fn errs_on_unexpected_selection_value() -> Result<()> {
    let mut app = App::new();
    app.setup_dialogue_runner().start_node("Start");
    app.continue_dialogue_and_update_n_times(4);
    app.dialogue_runner_mut()
        .select_option(OptionId(2))
        .unwrap_err();

    Ok(())
}

#[test]
fn errs_on_unexpected_line_id() -> Result<()> {
    let mut app = App::new();
    app.setup_dialogue_runner().start_node("Start");
    app.continue_dialogue_and_update_n_times(4);
    app.dialogue_runner_mut()
        .select_option_by_line_id(LineId("line:1".to_string()))
        .unwrap_err();

    Ok(())
}

#[test]
fn option_selection_implies_continue() -> Result<()> {
    let mut app = App::new();
    app.setup_dialogue_runner().start_node("Start");
    app.continue_dialogue_and_update_n_times(4);

    app.dialogue_runner_mut().select_option(OptionId(0))?;
    assert_events!(app contains [
        PresentLine with |event| event.line.text == lines()[6],
        PresentOptions (n = 0),
    ]);

    Ok(())
}

#[test]
fn can_show_option_selection_as_line() -> Result<()> {
    let mut app = App::new();
    {
        let mut dialogue_runner = app.setup_dialogue_runner();
        dialogue_runner.start_node("Start");
        dialogue_runner.run_selected_options_as_lines(true);
    }
    app.continue_dialogue_and_update_n_times(3);
    app.dialogue_runner_mut().continue_in_next_update();
    assert_events!(app contains [
        PresentLine (n = 0),
        PresentOptions with |event| event.options.len() == 2 && event.options.iter().all(|o| o.is_available),
    ]);

    app.dialogue_runner_mut().select_option(OptionId(0))?;
    assert_events!(app contains [
        PresentLine with |event| event.line.text == "You: Never ever ever?",
        PresentOptions (n = 0),
    ]);

    app.dialogue_runner_mut().continue_in_next_update();
    assert_events!(app contains [
        PresentLine with |event| event.line.text == lines()[6],
        PresentOptions (n = 0),
    ]);

    Ok(())
}

#[test]
fn can_jump_around_nodes() -> Result<()> {
    let mut app = App::new();
    app.setup_dialogue_runner().start_node("Start");
    app.continue_dialogue_and_update_n_times(4);

    app.dialogue_runner_mut().select_option(OptionId(1))?;
    assert_events!(app contains [
        PresentLine with |event| event.line.text == lines()[10],
        PresentOptions (n = 0),
    ]);
    app.dialogue_runner_mut().continue_in_next_update();
    assert_events!(app contains [
        PresentLine (n = 0),
        PresentOptions with |event| event.options.len() == 3,
    ]);

    Ok(())
}

#[test]
fn can_select_unavailable_choice() -> Result<()> {
    let mut app = App::new();
    app.setup_dialogue_runner().start_node("Start");
    app.continue_dialogue_and_update_n_times(4);
    app.dialogue_runner_mut().select_option(OptionId(0))?;
    app.continue_dialogue_and_update();

    app.dialogue_runner_mut().continue_in_next_update();
    assert_events!(app contains [
        PresentLine (n = 0),
        PresentOptions with |event|
            event.options.len() == 2
            && event.options.iter().filter(|o| o.is_available).count() == 1
            && event.options.iter().filter(|o| !o.is_available).all(|o| o.id == OptionId(0)),
    ]);
    app.dialogue_runner_mut().select_option(OptionId(0))?;
    assert_events!(app contains [
        PresentLine with |event| event.line.text == lines()[6],
        PresentOptions (n = 0),
    ]);

    Ok(())
}

#[test]
fn can_select_by_line_id() -> Result<()> {
    let mut app = App::new();
    app.setup_dialogue_runner().start_node("Start");
    app.continue_dialogue_and_update_n_times(4);
    app.dialogue_runner_mut()
        .select_option_by_line_id(LineId("line:x1".to_string()))?;
    app.continue_dialogue_and_update();

    app.dialogue_runner_mut().continue_in_next_update();
    assert_events!(app contains [
        PresentLine (n = 0),
        PresentOptions with |event|
            event.options.len() == 2
            && event.options.iter().filter(|o| o.is_available).count() == 1
            && event.options.iter().filter(|o| !o.is_available).all(|o| o.id == OptionId(0)),
    ]);
    app.dialogue_runner_mut().select_option(OptionId(0))?;

    assert_events!(app contains [
        PresentLine with |event| event.line.text == lines()[6],
        PresentOptions (n = 0),
    ]);

    Ok(())
}

#[test]
fn delivers_options_with_localizations_from_another_asset_root() -> Result<()> {
    let dir = tempdir()?;
    fs::create_dir(dir.path().join("options"))?;
    for file in ["options/options.yarn", "options/options.yarnproject"] {
        fs::copy(
            project_root_path().join("assets").join(file),
            dir.path().join(file),
        )?;
    }
    compile_yarn(dir.path(), &["options/options.yarnproject"], "options");
    let mut app = App::new();
    app.setup_default_plugins_for_path(dir.path())
        .setup_dialogue_runner_with_localizations()
        .start_node("Start");

    assert_events!(app contains [
        PresentLine with |event| event.line.text == lines()[0],
    ]);

    Ok(())
}

trait OptionTestAppExt {
    fn setup_dialogue_runner(&mut self) -> Mut<'_, DialogueRunner>;
    fn setup_dialogue_runner_with_localizations(&mut self) -> Mut<'_, DialogueRunner>;
}

impl OptionTestAppExt for App {
    fn setup_dialogue_runner(&mut self) -> Mut<'_, DialogueRunner> {
        self.setup_default_plugins()
            .add_plugins(YarnSpinnerPlugin::with_projects([YarnProjectSource::file(
                "options/options.yarnproject",
            )]))
            .add_plugins(AssertionPlugin)
            .dialogue_runner_mut()
    }

    fn setup_dialogue_runner_with_localizations(&mut self) -> Mut<'_, DialogueRunner> {
        self.add_plugins(
            YarnSpinnerPlugin::with_projects([YarnProjectSource::file("options/options.yarnproject")])
                .with_localizations(Localizations {
                    base_localization: "en-US".into(),
                    translations: vec!["de-CH".into()],
                }),
        )
        .add_plugins(AssertionPlugin)
        .dialogue_runner_mut()
    }
}

fn lines() -> Vec<String> {
    let mut lines: Vec<_> = include_str!("../assets/options/options.yarn")
        .lines()
        .filter(|l| !l.starts_with("title:"))
        .filter(|l| !l.starts_with("position:"))
        .filter(|l| !l.starts_with("---"))
        .filter(|l| !l.starts_with("==="))
        .filter(|l| !l.is_empty())
        .map(|line| line.trim().to_owned())
        .collect();
    lines.pop();
    lines
}
