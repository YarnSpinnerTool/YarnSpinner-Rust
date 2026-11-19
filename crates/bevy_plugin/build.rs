use yarnspinner_build_scripts::*;

pub fn main() {
    clean("assets");
    precompile_yarn(Extensions::Both, "assets");
}
