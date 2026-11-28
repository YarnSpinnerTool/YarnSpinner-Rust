# Yarn Spinner for Rust

[![Crates.io](https://img.shields.io/crates/v/bevy_yarnspinner.svg)](https://crates.io/crates/bevy_yarnspinner)
[![Docs](https://docs.rs/bevy_yarnspinner/badge.svg)](https://docs.rs/bevy_yarnspinner/latest/bevy_yarnspinner/)
[![Discord](https://img.shields.io/discord/754171172693868585.svg?label=&logo=discord&logoColor=ffffff&color=7389D8&labelColor=6A7EC2)](https://discord.gg/yarnspinner)
> **Note:**
> Yarn Spinner for Rust is a work-in-progress project. We don't currently offer any official support for it. We encourage you to
> file [issues](https://github.com/YarnSpinnerTool/YarnSpinner-Rust/issues/new) if you have them, and to join the official [Yarn Spinner Discord](https://discord.gg/yarnspinner) to discuss the
> project!

The Rust port of Yarn Spinner, the friendly tool for writing game dialogue. Read more on [docs.yarnspinner.dev](https://docs.yarnspinner.dev/yarn-spinner-for-other-engines/bevy) or check out
the [live demo](https://janhohenheim.itch.io/yarnspinner-rust-demo), which was written using the [Bevy engine](https://bevyengine.org/).
This project offers first class support for Bevy and assumes you are using it. If you are not, check out
the [example for using Yarn Spinner without Bevy](https://github.com/YarnSpinnerTool/YarnSpinner-Rust/tree/main/examples/yarnspinner_without_bevy)

[![Yarn Spinner for Rust Demo](https://img.itch.zone/aW1hZ2UvMjExMjc5NC8xMjQ0MjEwNy5wbmc=/original/LpAOnR.png)](https://janhohenheim.itch.io/yarnspinner-rust-demo)

## Quickstart

Taken straight from our [examples](https://github.com/YarnSpinnerTool/YarnSpinner-Rust/tree/main/examples/bevy_yarnspinner):

First, let's add our dependencies:

```bash
cargo add bevy bevy_yarnspinner bevy_yarnspinner_example_dialogue_view
cargo add --build yarnspinner_build_scripts
```

Now, the `main.rs`:

```rust,no_run
use bevy::prelude::*;
use bevy_yarnspinner::prelude::*;
use bevy_yarnspinner_example_dialogue_view::prelude::*;

/// The project this example runs. Loading a specific `.yarnproject` file keeps us
/// from loading every project in the assets folder. To load all projects under a
/// folder instead, use `YarnProjectSource::folder("dialogue")`. Note that
/// directory scanning does not work for wasm and android.
fn hello_world() -> YarnProjectSource {
    YarnProjectSource::file("dialogue/hello_world.yarnproject")
}

fn main() {
    let mut app = App::new();
    app.add_plugins((
        DefaultPlugins,
        // Register the Yarn Spinner plugin by adding a set of source files.
        YarnSpinnerPlugin::from_sources([hello_world()]),
        // Initialize the bundled example UI
        ExampleYarnSpinnerDialogueViewPlugin::new(),
    ))
    .add_systems(Startup, setup_camera)
    // Spawn the dialogue runner once the project has loaded. The condition stops
    // this from running again after the runner exists.
    .add_systems(
        Update,
        spawn_dialogue_runner.run_if(not(any_with_component::<DialogueRunner>)),
    )
    .run();
}

fn setup_camera(mut commands: Commands) {
    commands.spawn(Camera2d);
}

fn spawn_dialogue_runner(mut runners: DialogueRunners, projects: Res<YarnProjects>) -> Result {
    // Look up the handle of the project we loaded in `main`.
    let Some(project) = projects.get_handle(hello_world()) else {
        return Ok(());
    };
    // Wait until the project has finished loading. Errors if it failed to load.
    if runners.is_ready(project)? {
        // Spawn a dialogue runner and immediately start showing the dialogue to the player.
        runners.spawn_and_start(project, "HelloWorld")?;
    }
    Ok(())
}
```

Then, a `build.rs` script to precompile our yarn sources before running. The script below will execute `ysc`, the YarnSpinner compiler, for every `.yarnproject` file found in the `assets` directory (relative to the project root). `bevy_yarnspinner` loads the files `ysc`
produces, so they must exist before the app starts.

You can skip this script if you compile the sources yourself, or if you enable
Bevy's `file_watcher` feature, but it's generally safer to have it. Enabling
`file_watcher` will allow the app to run `ysc` itself whenever a project is
loaded or changed. Runtime compilation is not available on Wasm or Android.

Either way, `ysc` must be installed and available on `$PATH` at the supported version (see
`bevy_yarnspinner::SUPPORTED_YSC_VERSION`). 

```rust,no_run
use yarnspinner_build_scripts::*;

/// This scans for all .yarnproject files recursively,
/// starting at `$CARGO_MANIFEST_DIR/assets`.
pub fn main() {
    precompile_yarn(Targets::AllYarnProjects, "assets");
}
```

The project file, `assets/dialogue/hello_world.yarnproject`, lists the Yarn
files that make up the project. You can generate one with `ysc create-proj`:

```json
{
  "projectFileVersion": 2,
  "sourceFiles": ["hello_world.yarn"],
  "excludeFiles": [],
  "localisation": {},
  "baseLanguage": "en",
  "compilerOptions": {}
}
```

And finally, the `assets/dialogue/hello_world.yarn`:

```text
title: HelloWorld
---
Hello World! To continue the dialogue, click with your mouse, press the space bar or the enter key.
These are options. You can select one by clicking on it or pressing the corresponding number on your keyboard.
-> Some cool option
-> Some other cool option
Now we'll jump to another node!
<<jump AnotherNode>>

===

title: AnotherNode
---
Now, a character will talk. Notice how the upper left corner of the dialogue will show their name.
Hohenheim: Hi, I'm Jan Hohenheim, creator of Yarn Spinner for Rust. I hope you enjoy using it!
Let's set a condition. Do you prefer dogs or cats?
-> Dogs
    <<set $animal = "dog">>
-> Cats
    <<set $animal = "cats">>
-> Turtles
    I, uuuh... okay, why not.
    <<set $animal = "turtles">>
Now let's print the result of the condition. Your preference is...
(Drum roll)
<<if $animal == "dog">>
Dogs! Arf Arf!
<<elseif $animal == "cats">>
Cats! (Can't say I agree, but you do you)
<<else>>
Turtles! Solid choice.
<<endif>>
Et voilà! That was all. Thanks for checking out Yarn Spinner for Rust! Continuing from the last node will exit the dialogue.
===
```

## Examples

To run the examples, switch to the correct dir:

```sh
# For Bevy examples:
cd examples/bevy_yarnspinner
# Or, for non-Bevy examples:
cd examples/yarnspinner_without_bevy
```

then list the available examples with
```sh
cargo run --bin
```

finally, pick something from the list, e.g.

```sh
cargo run --bin hello_world
```

The Bevy demo game is in `demo` and can be run by using

```sh
cd demo
cargo run
```

## Development

You will need to have the correct version of `ysc` installed in your path. We
have included the YarnSpinner-Console repo as a submodule and have a script at
`./scripts/install-ysc.sh` to make this as easy as possible. We recommend using
[direnv](https://direnv.net/) to automatically add the compiled `ysc` to your
path. In most cases, checking `ysc --version` will suffice, but because we
sometimes work with in-development builds the --version flag will output an
inaccurate version number. For this reason we compare its `YarnSpinner.dll` version with
the "Yarn Spinner" column of the version table below. 

Set up:

```sh
git clone --recursive https://github.com/YarnSpinnerTool/YarnSpinner-Rust
cd YarnSpinner-Rust
./scripts/install-ysc.sh
./tools/ysc version
```

## Version Table

| Bevy        | Yarn Spinner for Rust | Yarn Spinner | 
|-------------|---------------------- |--------------|
| 0.20        | 0.10                  | 2.5.0        |
| 0.19        | 0.9                   | 2.5.0        |
| 0.18        | 0.8                   | 2.5.0        |
| 0.18        | 0.7                   | 2.3.0        |
| 0.17        | 0.6                   | 2.3.0        |
| 0.16        | 0.5                   | 2.3.0        |
| 0.15        | 0.4                   | 2.3.0        |
| 0.14        | 0.3                   | 2.3.0        |
| 0.13        | 0.2                   | 2.3.0        |
| 0.12        | 0.1                   | 2.3.0        |
