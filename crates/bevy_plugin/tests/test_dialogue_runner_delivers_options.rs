use anyhow::Result;
use bevy::ecs::system::SystemState;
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
    app.dialogue_runner_mut().request_continue().unwrap();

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
    app.dialogue_runner_mut().request_continue().unwrap();
    assert_events!(app contains [
        PresentLine (n = 0),
        PresentOptions with |event| event.options.len() == 2 && event.options.iter().all(|o| o.is_available),
    ]);

    app.dialogue_runner_mut().select_option(OptionId(0))?;
    assert_events!(app contains [
        PresentLine with |event| event.line.text == "You: Never ever ever?",
        PresentOptions (n = 0),
    ]);

    app.dialogue_runner_mut().request_continue().unwrap();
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
    app.dialogue_runner_mut().request_continue().unwrap();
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

    app.dialogue_runner_mut().request_continue().unwrap();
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

    app.dialogue_runner_mut().request_continue().unwrap();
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
    for file in [
        "options/options.yarn",
        "options/options.yarnproject",
        "options/options.yarnc",
        "options/options-Lines.csv",
        "options/options-Metadata.csv",
    ] {
        fs::copy(
            project_root_path().join("assets").join(file),
            dir.path().join(file),
        )?;
    }
    let mut app = App::new();
    app.setup_default_plugins_for_path(dir.path())
        .setup_dialogue_runner_with_localizations()
        .start_node("Start");

    assert_events!(app contains [
        PresentLine with |event| event.line.text == lines()[0],
    ]);

    Ok(())
}

// Continuing while the dialogue waits for an option selection.

/// Starts the options fixture and advances until its options are presented.
fn app_waiting_for_option() -> App {
    let mut app = App::new();
    app.setup_dialogue_runner().start_node("Start");
    app.continue_dialogue_and_update_n_times(4);
    assert!(app.dialogue_runner().is_waiting_for_option_selection());
    app
}

#[test]
fn continue_in_next_update_while_waiting_for_option_fails() {
    let mut app = app_waiting_for_option();
    assert!(app.dialogue_runner_mut().request_continue().is_err());
}

#[test]
fn continue_dialogue_while_waiting_for_option_errs_and_keeps_dialogue_usable() -> Result<()> {
    let mut app = app_waiting_for_option();
    let entity = app.dialogue_runner_entity();

    let mut system_state: SystemState<DialogueRunners> = SystemState::new(app.world_mut());
    let mut runners = system_state.get_mut(app.world_mut())?;
    let result = runners.continue_dialogue(entity);
    system_state.apply(app.world_mut());
    let ok = matches!(result,
        Err(DialogueRunnersError::CannotContinue(ref inner, e))
            if e == entity && matches!(**inner, DialogueRunnersError::WaitingForOptionSelection)
    );
    assert!(ok, "continue_dialogue returned {result:?}");

    // The rejected call has no effect on the next update...
    assert!(!app.dialogue_runner().will_continue_in_next_update());
    app.update();
    assert!(app.dialogue_runner().is_waiting_for_option_selection());

    // ...and the dialogue proceeds normally once an option is selected.
    app.dialogue_runner_mut().select_option(OptionId(0))?;
    assert_events!(app contains [
        PresentLine with |event| event.line.text == lines()[6],
        PresentOptions (n = 0),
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
            .add_plugins(YarnSpinnerPlugin::from_sources([YarnProjectSource::file(
                "options/options.yarnproject",
            )]))
            .add_plugins(AssertionPlugin)
            .dialogue_runner_mut()
    }

    fn setup_dialogue_runner_with_localizations(&mut self) -> Mut<'_, DialogueRunner> {
        self.add_plugins(YarnSpinnerPlugin::from_sources([YarnProjectSource::file(
            "options/options.yarnproject",
        )]))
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
