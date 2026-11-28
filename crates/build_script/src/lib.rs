use std::{
    env::var,
    fs::{read_dir, remove_file},
    io,
    path::{Path, PathBuf},
    process::{Command, ExitStatus, Stdio},
};

use thiserror::Error;
pub use yarnspinner_core::prelude::SUPPORTED_YSC_VERSION;
use yarnspinner_core::prelude::*;

/// The `ysc` executable: the `YSC` environment variable if set, otherwise `ysc` on the `PATH`.
/// Matches the default of `YscSettings::ysc_path` in `bevy_yarnspinner`.
pub fn ysc_path() -> PathBuf {
    std::env::var_os("YSC")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("ysc"))
}

/// Run `ysc compile $PATH -o $ROOT`
pub fn compile(path: &str, root: &str) -> std::io::Result<ExitStatus> {
    Command::new(ysc_path())
        .args(["compile", path, "-o", root])
        .spawn()?
        .wait()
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
            )
            .expect("ysc should succeed");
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

/// What are we trying to compile?
pub enum Targets {
    /// Compile based on .yarnprojects.
    AllYarnProjects,
    /// Compile each yarn file manually.
    AllYarnFiles,
    /// Compile .yarnproject files first, then scan the remaining yarn files and build them manually.
    /// Mainly useful for testing in the project itself. There is no corresponding bevy plugin.
    AllYarnProjectsAndFiles,
    /// Specifies specific files to compile, relative to the asset root.
    SpecificFiles(Vec<PathBuf>),
}
impl Targets {
    /// Creates a [`Targets::SpecificFiles`] based on the paths passed. These are
    /// relative to the `root` passed to [`precompile_yarn`]. For recursive search,
    /// see the other variants.
    pub fn new<P: AsRef<Path>>(files: impl IntoIterator<Item = P>) -> Self {
        Self::SpecificFiles(
            files
                .into_iter()
                .map(|p| p.as_ref().to_path_buf())
                .collect(),
        )
    }
}

/// This function is intended to be used in `build.rs` scripts in order to
/// precompile all relevant yarn files. In bevy, for example, this allows users
/// to build their projects without asset hot reloading enabled. The mode used
/// corresponds to the `targets` parameter: see [`Targets`] for more details.
/// The root path is relative to the `CARGO_MANIFEST_DIR`. To get e.g.
/// `assets/dialogue` simply pass "assets/dialogue".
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
/// precompile_yarn(Targets::AllYarnProjects, "assets/dialogue");
///
/// // Separately compiles all `.yarn` files at `$CARGO_MANIFEST_DIR/assets/dialogue`
/// precompile_yarn(Targets::AllYarnFiles, "assets/dialogue");
///
/// // Compiles only the given files
/// precompile_yarn(Targets::new(["normal.yarnproject"]), "assets/dialogue");
///
/// # // clean
/// # clean("assets/dialogue");
/// ```
pub fn precompile_yarn(targets: Targets, root: impl AsRef<Path>) {
    println!("cargo::rerun-if-env-changed=YSC");
    check_ysc().unwrap();
    let root = Path::new(&var("CARGO_MANIFEST_DIR").expect("set by compiler")).join(root);
    match targets {
        Targets::SpecificFiles(targets) => specific_files(targets, root),
        _ => recursive_scan(targets, root),
    }
}

const YSC_INSTALL_HELP: &str = "Download ysc from github here
    <https://github.com/YarnSpinnerTool/YarnSpinner-Console/releases>,
    or run `dotnet tool install --global YarnSpinner.Console`";

#[derive(Error, Debug)]
pub enum YscError {
    #[error("ysc must be on $PATH, or $YSC must point to it\n{0}\n{YSC_INSTALL_HELP}")]
    ENOENT(io::Error),
    #[error("ysc failed.\n{0:?}")]
    Failed(ExitStatus),
    #[error(
        "The ysc version you have installed does not match the expected version.\nexpected: {SUPPORTED_YSC_VERSION}\n got: {0}\n{YSC_INSTALL_HELP}"
    )]
    UnsupportedVersion(String),
}

/// Checks that the ysc version matches the version supported by this tool by
/// calling `ysc version` and matching the YarnSpinner.dll version.
pub fn check_ysc() -> Result<(), YscError> {
    let output = Command::new(ysc_path())
        .args(["version"])
        .stdout(Stdio::piped())
        .output()
        .map_err(YscError::ENOENT)?;
    if !output.status.success() {
        return Result::Err(YscError::Failed(output.status));
    }
    let str = String::from_utf8(output.stdout).expect("ysc should emit valid utf-8 output");
    let actual_version = str
        .lines()
        .find_map(|line| line.strip_prefix("YarnSpinner.dll version "));

    // e.g. 2.5.0.0 != 2.5.0 but they are prefix equivalent.
    if actual_version
        .as_ref()
        .map(|v| v.contains(SUPPORTED_YSC_VERSION))
        .unwrap_or_default()
    {
        Ok(())
    } else {
        Err(YscError::UnsupportedVersion(
            actual_version.unwrap_or("(missing)").to_string(),
        ))
    }
}

fn recursive_scan(targets: Targets, root: PathBuf) {
    let mut compiled = vec![];
    if matches!(
        targets,
        Targets::AllYarnProjects | Targets::AllYarnProjectsAndFiles
    ) {
        // precompile any yarnprojects by scanning recursively
        // we need to know which files are compiled here so we don't compile them twice
        scan_recursive(&root, ScanTarget::YarnProject, &mut compiled, false);
    }
    if matches!(
        targets,
        Targets::AllYarnFiles | Targets::AllYarnProjectsAndFiles
    ) {
        // precompile any discovered .yarn files EXCLUDING those already compiled in the yarn projects
        scan_recursive(&root, ScanTarget::YarnFile, &mut compiled, false);
    }
}

fn specific_files(targets: Vec<PathBuf>, root: PathBuf) {
    for path in targets {
        let parent = path.parent().unwrap();
        let output_path = root.join(parent);
        let input_path = root.join(path);
        compile(
            &input_path.to_string_lossy(),
            &output_path.to_string_lossy(),
        )
        .unwrap();
    }
}

/// removes all -Lines.csv, -Metadata.csv, and .yarnc files.
pub fn clean(root: impl AsRef<Path>) {
    scan_recursive(&root, ScanTarget::Output, &mut vec![], false);
}

/// compiles everything then cleans.
#[test]
pub fn test_e2e() {
    let root = "assets/recursive";

    let mut before = vec![];
    scan_recursive(root, ScanTarget::YarnFile, &mut before, true);
    scan_recursive(root, ScanTarget::YarnProject, &mut before, true);

    precompile_yarn(Targets::AllYarnProjectsAndFiles, root);
    clean("assets");

    // ensure nondestructive
    // this isn't efficient but who cares it's a test
    let mut after = vec![];
    scan_recursive(root, ScanTarget::YarnFile, &mut after, true);
    scan_recursive(root, ScanTarget::YarnProject, &mut after, true);
    assert_eq!(after, before);
}

#[test]
pub fn test_specific_files() {
    let root = "assets/specific";
    let mut before = vec![];
    scan_recursive(root, ScanTarget::YarnFile, &mut before, true);
    scan_recursive(root, ScanTarget::YarnProject, &mut before, true);

    precompile_yarn(
        Targets::new(["files/loose-1.yarn", "project/normal.yarnproject"]),
        root,
    );

    // ensure nondestructive
    // this isn't efficient but who cares it's a test
    let mut after = vec![];
    scan_recursive(root, ScanTarget::YarnFile, &mut after, true);
    scan_recursive(root, ScanTarget::YarnProject, &mut after, true);
    assert_eq!(after, before);

    let mut expected = vec![
        "files/loose-1-Lines.csv",
        "files/loose-1-Metadata.csv",
        "files/loose-1.yarnc",
        "project/normal-Lines.csv",
        "project/normal-Metadata.csv",
        "project/normal.yarnc",
    ]
    .into_iter()
    .map(|p| PathBuf::from(root).join(p))
    .collect::<Vec<_>>();
    expected.sort();

    let mut output = vec![];
    scan_recursive(root, ScanTarget::Output, &mut output, true);
    output.sort();
    assert_eq!(output, expected);
}

/// check that scans cover the correct files
#[test]
pub fn scans() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/recursive");
    let mut found = vec![];

    let mut covered_by_yarnprojects = [
        "/nested/deeply/deeply-nested.yarnproject",
        "/nested/deeply/file.yarn",
        "/exclusions-project/excludes.yarnproject",
        "/exclusions-project/file.yarn",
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
