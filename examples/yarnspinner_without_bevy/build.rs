use std::{fs::read_dir, path::Path, process::Command};

// precompile any discovered .yarn files
// This corresponds to manual mode
pub fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("assets")
        .join("dialogue");

    for file in read_dir(&root)
        .expect("root path should exist")
        .filter_map(|f| {
            let f = f.ok()?;
            f.file_name().to_str()?.ends_with(".yarn").then_some(f)
        })
    {
        let path = file.path();
        Command::new("ysc")
            .args([
                "compile",
                &path.to_string_lossy(),
                "-o",
                &root.to_string_lossy(),
            ])
            .spawn()
            .expect("yarnc project compilation should succeed")
            .wait()
            .expect("yarnc project compilation should succeed");
    }
}
