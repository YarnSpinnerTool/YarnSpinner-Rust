use std::path::Path;
use yarnspinner_build_scripts::*;

fn main() {
    // this is necessary or the published crate will fail,
    // as it doesn't ship with the assets directory
    if Path::new("assets").is_dir() {
        precompile_yarn(Targets::AllYarnProjects, "assets");
    }
}
