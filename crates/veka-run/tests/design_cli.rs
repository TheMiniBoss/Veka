use std::{fs, process::Command};
use veka_project::{Layout, Project};

#[test]
fn cli_modes_and_project_exceptions() {
    let name = format!("veka-design-cli-{}", std::process::id());
    let p = Project::create(&std::env::temp_dir(), &name, Layout::Folder).unwrap();
    let file = p.resolve(&p.manifest.entree);
    fs::write(
        &file,
        format!("view {} {{ Text(\"hello\").padding(12) }}", p.manifest.vue),
    )
    .unwrap();
    let run = |args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_veka-run"))
            .current_dir(p.root())
            .arg("check")
            .args(args)
            .output()
            .unwrap();
        (out.status.code().unwrap(), String::from_utf8(out.stderr).unwrap())
    };
    let ordinary = run(&[&p.manifest.entree]);
    assert_eq!(ordinary.0, 0, "{ordinary:?}");
    assert!(!ordinary.1.contains("VG-"));
    let warn = run(&["--design", &p.manifest.entree]);
    assert_eq!(warn.0, 0, "{warn:?}");
    assert!(warn.1.contains("warning: VG-SPACING-01"), "{warn:?}");
    let strict = run(&["--deny-design"]);
    assert_eq!(strict.0, 1, "{strict:?}");
    assert!(strict.1.contains("VG-SPACING-01"));
    fs::write(
        p.root().join("veka.toml"),
        "[design]\nallow = [\"VG-SPACING-01\"]",
    )
    .unwrap();
    for args in [vec!["--deny-design"], vec![&p.manifest.entree, "--deny-design"]] {
        let out = run(&args);
        assert_eq!(out.0, 0, "{out:?}");
    }
    fs::write(&file, "view App { Text(").unwrap();
    assert_eq!(run(&["--design", &p.manifest.entree]).0, 1);
    fs::write(p.root().join("veka.toml"), "[design]\nallow = 42").unwrap();
    assert_eq!(run(&["--design"]).0, 2);
    assert_eq!(run(&["--other"]).0, 2);
    fs::remove_dir_all(p.root()).unwrap();
}
