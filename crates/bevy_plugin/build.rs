use yarnspinner_build_scripts::*;

pub fn main() {
    precompile_yarn(Targets::AllYarnProjects, "assets");
}
