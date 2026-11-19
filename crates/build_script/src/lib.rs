use std::{
    env::var,
    fs::{read_dir, remove_file},
    path::{Path, PathBuf},
    process::Command,
};

use yarnspinner_core::prelude::*;

fn compile(path: &str, root: &str) {
    let ok = Command::new("ysc")
        .args(["compile", path, "-o", root])
        .spawn()
        .unwrap()
        .wait()
        .unwrap()
        .success();
    if !ok {
        // early exit?
        panic!("ysc did not succeed.")
    }
}

#[derive(Copy, Clone)]
enum ScanTarget {
    YarnProject,
    YarnFile,
    Output,
}
impl ScanTarget {
    fn extensions(&self) -> impl Iterator<Item = &&'static str> {
        match self {
            ScanTarget::YarnProject => [".yarnproject"].iter(),
            ScanTarget::YarnFile => [".yarn"].iter(),
            ScanTarget::Output => ["-Lines.csv", "-Metadata.csv", ".yarnc"].iter(),
        }
    }
}

// returns vec of all compilation targets
fn scan_recursive(
    root_path: impl AsRef<Path>,
    scan_target: ScanTarget,
    found: &mut Vec<PathBuf>,
    dry_run: bool,
) {
    for file in read_dir(&root_path).expect("root path must exist") {
        if let Err(e) = file {
            println!("cargo::warning={e}");
            continue;
        }
        if let Some(dir) = file
            .as_ref()
            .ok()
            .filter(|f| f.file_type().expect("fails on symlinks").is_dir())
        {
            // note: no tail recursion optimization here but that's ok bc you really shouldn't have a very deep asset folder
            scan_recursive(dir.path(), scan_target, found, dry_run);
        };
        let Some(file) = file.ok().filter(|f| {
            // extension matches and it's not already compiled
            scan_target
                .extensions()
                .find(|ext| f.file_name().to_string_lossy().ends_with(**ext))
                .is_some()
                && !found.contains(&f.path())
        }) else {
            continue;
        };

        // change detection for build scripts
        println!("cargo::rerun-if-changed={}", file.path().display());

        // clean if scanning for output, otherwise compile
        if dry_run {
            println!("Found {:?}", file.path());
        } else if matches!(scan_target, ScanTarget::Output) {
            remove_file(file.path()).expect("file should exist");
        } else {
            compile(
                &file.path().to_string_lossy(),
                &root_path.as_ref().to_string_lossy(),
            );
        }

        // append to output
        if matches!(scan_target, ScanTarget::YarnProject) {
            let project = Project::load_from_file(file.path()).expect("file exists");
            let source_files = project.source_files().unwrap();
            let source_files = source_files.iter().map(|f| root_path.as_ref().join(f));
            found.extend(source_files);
        }
        found.push(file.path());
    }
}

/// Which extensions to compile?
pub enum Extensions {
    /// Compile based on .yarnprojects. This corresponds to `bevy_yarnspinner`'s `ProjectYarnSpinnerPlugin`
    YarnProject,
    /// Compile each yarn file manually. This corresponds to `bevy_yarnspinner`'s `ManualYarnSpinnerPlugin`
    YarnFile,
    /// Compile .yarnproject files first, then scan the remaining yarn files and build them manually.
    /// Mainly useful for testing in the project itself. There is no corresponding bevy plugin.
    Both,
}

/// Precompiles all yarn files on build. Allows users to build their projects without asset hot reloading enabled.
/// The mode used corresponds to the [`Extensions`] variable; see its docs for more details.
/// The root path is relative to the `CARGO_MANIFEST_DIR`. To get e.g. `assets/dialogue` simply pass "assets/dialogue".
///
/// This function emits [magic change detection
/// strings](https://doc.rust-lang.org/cargo/reference/build-scripts.html#rerun-if-changed)
/// to reduce the number of times the project must recompile. The build script will re-run
/// if _any_ of the detected yarn files are modified.
///
/// ## Example
///
/// ```rust
/// use yarnspinner_build_scripts::*;
///
/// // Compiles `.yarnproject` files at `$CARGO_MANIFEST_DIR/assets/dialogue`
/// precompile_yarn(Extensions::YarnProject, "assets/dialogue");
///
/// // Separately compiles all `.yarn` files at `$CARGO_MANIFEST_DIR/assets/dialogue`
/// precompile_yarn(Extensions::YarnFile, "assets/dialogue");
///
/// # // clean
/// # clean("assets/dialogue");
/// ```
pub fn precompile_yarn(extensions: Extensions, root: impl AsRef<Path>) {
    let root = Path::new(&var("CARGO_MANIFEST_DIR").expect("set by compiler")).join(root);
    let mut compiled = vec![];
    if matches!(extensions, Extensions::YarnProject | Extensions::Both) {
        // precompile any yarnprojects by scanning recursively
        // we need to know which files are compiled here so we don't compile them twice
        scan_recursive(&root, ScanTarget::YarnProject, &mut compiled, false);
    }
    if matches!(extensions, Extensions::YarnFile | Extensions::Both) {
        // precompile any discovered .yarn files EXCLUDING those already compiled in the yarn projects
        // This corresponds to manual mode
        scan_recursive(&root, ScanTarget::YarnFile, &mut compiled, false);
    }
}

/// removes all -Lines.csv, -Metadata.csv, and .yarnc files.
pub fn clean(root: impl AsRef<Path>) {
    scan_recursive(&root, ScanTarget::Output, &mut vec![], false);
}

/// compiles everything then cleans.
#[test]
pub fn test_e2e() {
    let root = "assets";

    let mut before = vec![];
    scan_recursive(root, ScanTarget::YarnFile, &mut before, true);
    scan_recursive(root, ScanTarget::YarnProject, &mut before, true);
    scan_recursive(root, ScanTarget::Output, &mut before, true);

    precompile_yarn(Extensions::Both, root);
    clean("assets");

    // ensure nondestructive
    // this isn't efficient but who cares it's a test
    let mut after = vec![];
    scan_recursive(root, ScanTarget::YarnFile, &mut after, true);
    scan_recursive(root, ScanTarget::YarnProject, &mut after, true);
    scan_recursive(root, ScanTarget::Output, &mut after, true);
    assert_eq!(after, before);
}

/// check that scans cover the correct files
#[test]
pub fn scans() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
    let mut found = vec![];

    let mut covered_by_yarnprojects = [
        "/nested/deeply/deeply-nested.yarnproject",
        "/nested/deeply/file.yarn",
        "/exclusions-project/excludes.yarnproject",
        "/exclusions-project/file.yarn",
        "/dialogue/normal.yarnproject",
        "/dialogue/file.yarn",
    ];
    covered_by_yarnprojects.sort();
    scan_recursive(&root, ScanTarget::YarnProject, &mut found, true);

    found.sort();
    let found_yarnproject_files = found
        .clone()
        .iter()
        .map(|f| {
            let str = f.to_string_lossy();
            let root = root.to_string_lossy();
            str.trim_prefix(&*root).to_owned()
        })
        .collect::<Vec<_>>();
    assert_eq!(&found_yarnproject_files, &covered_by_yarnprojects);

    let loose = [
        "/exclusions-project/not-me.yarn",
        "/loose/loose-1.yarn",
        "/loose/loose-2.yarn",
        "/loose/loose-3.yarn",
    ];
    scan_recursive(&root, ScanTarget::YarnFile, &mut found, true);

    let intersection = found
        .clone()
        .iter()
        .filter_map(|f| {
            let str = f.to_string_lossy();
            let root = root.to_string_lossy();
            let trimmed = str.trim_prefix(&*root).to_owned();
            loose.contains(&&*trimmed).then_some(trimmed)
        })
        .collect::<Vec<_>>();
    assert_eq!(intersection.len(), loose.len());
}
