use std::{error::Error, fs, process::Command};

#[test]
fn git_keeps_project_files_and_ignores_local_artifacts() -> Result<(), Box<dyn Error>> {
    let repo = tempfile::tempdir()?;
    let init = Command::new("git")
        .current_dir(repo.path())
        .args(["init", "--quiet", "--template="])
        .output()?;
    assert!(
        init.status.success(),
        "{}",
        String::from_utf8_lossy(&init.stderr)
    );

    fs::write(
        repo.path().join(".gitignore"),
        include_bytes!("../.gitignore"),
    )?;
    for file in [
        "Cargo.lock",
        "src/main.rs",
        "tests/protocol47.py",
        "FONTS EXTRAS/notes.md",
        "FONTS EXTRAS/tools/Reference.java",
        "FONTS EXTRAS/target/end-ref/Reference.java",
        "FONTS EXTRAS/target/terrain.bin",
        "FONTS EXTRAS/target/tmp/BiomeVectors.java",
        "FONTS EXTRAS/target/layout.txt",
        "FONTS EXTRAS/target/verify_vanilla.py",
        "FONTS EXTRAS/target/debug/syrust.exe",
        "FONTS EXTRAS/target/Reference.class",
        "FONTS EXTRAS/target/server.jar",
        "FONTS EXTRAS/target/latest.log",
        "FONTS EXTRAS/tools/__pycache__/helper.pyc",
        "tools/Reference.java",
        "tools/Reference.class",
        "server.jar",
        "linux/coral_xdp.c",
        "data/seed",
        "target/debug/syrust",
        "server.log",
        "tests/tcp.log",
        "tools/__pycache__/rust_mcp.pyc",
    ] {
        let path = repo.path().join(file);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(path, [])?;
    }

    let files = Command::new("git")
        .current_dir(repo.path())
        .args(["ls-files", "--others", "--exclude-from=.gitignore"])
        .output()?;
    assert!(
        files.status.success(),
        "{}",
        String::from_utf8_lossy(&files.stderr)
    );
    assert_eq!(
        String::from_utf8(files.stdout)?.lines().collect::<Vec<_>>(),
        [
            ".gitignore",
            "Cargo.lock",
            "FONTS EXTRAS/notes.md",
            "FONTS EXTRAS/target/end-ref/Reference.java",
            "FONTS EXTRAS/target/layout.txt",
            "FONTS EXTRAS/target/terrain.bin",
            "FONTS EXTRAS/target/tmp/BiomeVectors.java",
            "FONTS EXTRAS/target/verify_vanilla.py",
            "FONTS EXTRAS/tools/Reference.java",
            "linux/coral_xdp.c",
            "src/main.rs",
        ]
    );
    Ok(())
}
