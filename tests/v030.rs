use serde_json::Value;
use std::fs;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use tempfile::TempDir;

#[cfg(windows)]
fn test_search_path(path: &Path) -> std::ffi::OsString {
    let mut dirs = vec![path.to_path_buf()];
    if let Some(root) = std::env::var_os("SystemRoot") {
        dirs.push(
            PathBuf::from(root)
                .join("System32")
                .join("WindowsPowerShell")
                .join("v1.0"),
        );
    }
    std::env::join_paths(dirs).unwrap()
}

#[cfg(not(windows))]
fn test_search_path(path: &Path) -> std::ffi::OsString {
    path.as_os_str().to_os_string()
}

fn run_in(home: &Path, cwd: &Path, args: &[&str], path: &Path) -> (i32, Value) {
    let search_path = test_search_path(path);
    let out = Command::new(env!("CARGO_BIN_EXE_skillzentrale"))
        .args(args)
        .current_dir(cwd)
        .env("SKILLZENTRALE_HOME", home)
        .env("PATH", search_path)
        .env("NO_COLOR", "1")
        .output()
        .expect("binary starts");
    let code = out.status.code().unwrap_or(-1);
    let text = String::from_utf8_lossy(&out.stdout);
    let value = serde_json::from_str(&text).unwrap_or_else(|_| {
        panic!(
            "stdout is not JSON ({code}): {text:?}; stderr: {}",
            String::from_utf8_lossy(&out.stderr)
        )
    });
    (code, value)
}

fn run_raw_in(home: &Path, cwd: &Path, args: &[&str], path: &Path) -> (i32, String) {
    let search_path = test_search_path(path);
    let out = Command::new(env!("CARGO_BIN_EXE_skillzentrale"))
        .args(args)
        .current_dir(cwd)
        .env("SKILLZENTRALE_HOME", home)
        .env("PATH", search_path)
        .env("NO_COLOR", "1")
        .output()
        .expect("binary starts");
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).to_string(),
    )
}

fn fixture() -> (TempDir, TempDir, TempDir) {
    (
        TempDir::new().unwrap(),
        TempDir::new().unwrap(),
        TempDir::new().unwrap(),
    )
}

fn program(bin: &Path, name: &str) {
    let filename = if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_string()
    };
    fs::write(bin.join(filename), b"").unwrap();
}

fn skill(root: &Path, name: &str, body: &str) -> PathBuf {
    let dir = root.join(name);
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("SKILL.md"),
        format!("---\nname: {name}\ndescription: Test skill\n---\n\n{body}\n"),
    )
    .unwrap();
    dir
}

#[test]
fn scan_defaults_to_installed_and_all_reveals_other_discovery_evidence() {
    let (home, project, bin) = fixture();
    program(bin.path(), "dsh");
    fs::create_dir_all(home.path().join(".dsh/skills")).unwrap();
    fs::create_dir_all(home.path().join(".claude")).unwrap();

    let (code, default_scan) = run_in(
        home.path(),
        project.path(),
        &["agent", "scan", "--global", "--json"],
        bin.path(),
    );
    assert_eq!(code, 0, "{default_scan}");
    let default_ids: Vec<&str> = default_scan["result"]["agents"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a["id"].as_str().unwrap())
        .collect();
    assert_eq!(default_ids, ["dsh"]);

    let (code, full_scan) = run_in(
        home.path(),
        project.path(),
        &["agent", "scan", "--global", "--all", "--json"],
        bin.path(),
    );
    assert_eq!(code, 0, "{full_scan}");
    let agents = full_scan["result"]["agents"].as_array().unwrap();
    assert!(agents
        .iter()
        .any(|a| a["id"] == "claude-code" && a["detection_status"] == "configuration_only"));
    assert!(!agents
        .iter()
        .any(|a| a["detection_status"] == "not_detected"));
}

#[test]
fn project_scope_is_hidden_without_entries_and_shown_once_content_exists() {
    let (home, project, bin) = fixture();
    program(bin.path(), "dsh");
    fs::create_dir_all(home.path().join(".dsh/skills")).unwrap();

    let (code, scan) = run_in(
        home.path(),
        project.path(),
        &["agent", "scan", "--json"],
        bin.path(),
    );
    assert_eq!(code, 0, "{scan}");
    let agents = scan["result"]["agents"].as_array().unwrap();
    assert_eq!(agents.len(), 1, "{scan}");
    assert_eq!(agents[0]["id"], "dsh");
    assert_eq!(agents[0]["scope"], "global");

    let (code, show) = run_in(
        home.path(),
        project.path(),
        &["agent", "show", "dsh", "--json"],
        bin.path(),
    );
    assert_eq!(code, 0, "{show}");
    assert_eq!(show["result"]["scopes"].as_array().unwrap().len(), 1);

    let (code, explicit) = run_in(
        home.path(),
        project.path(),
        &["agent", "show", "dsh", "--project", "--json"],
        bin.path(),
    );
    assert_eq!(code, 0, "{explicit}");
    assert_eq!(explicit["result"]["scopes"], serde_json::json!([]));

    fs::create_dir_all(project.path().join(".agents/skills")).unwrap();
    let (code, empty_root) = run_in(
        home.path(),
        project.path(),
        &["agent", "scan", "--json"],
        bin.path(),
    );
    assert_eq!(code, 0, "{empty_root}");
    assert!(!empty_root["result"]["agents"]
        .as_array()
        .unwrap()
        .iter()
        .any(|a| a["scope"] == "project"));

    skill(
        &project.path().join(".agents/skills"),
        "demo",
        "Project skill",
    );
    let (code, with_entry) = run_in(
        home.path(),
        project.path(),
        &["agent", "scan", "--json"],
        bin.path(),
    );
    assert_eq!(code, 0, "{with_entry}");
    assert!(with_entry["result"]["agents"]
        .as_array()
        .unwrap()
        .iter()
        .any(|a| a["id"] == "dsh" && a["scope"] == "project"));

    let (code, show_with_entry) = run_in(
        home.path(),
        project.path(),
        &["agent", "show", "dsh", "--json"],
        bin.path(),
    );
    assert_eq!(code, 0, "{show_with_entry}");
    let scopes: Vec<&str> = show_with_entry["result"]["scopes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["scope"].as_str().unwrap())
        .collect();
    assert_eq!(scopes, ["global", "project"]);
}

fn add_from_source(
    home: &Path,
    cwd: &Path,
    source: &Path,
    skills: &[&str],
    agents: &[&str],
    scope: &str,
    path: &Path,
) -> Value {
    let mut args = vec!["skill", "add", source.to_str().unwrap()];
    for skill in skills {
        args.extend(["--skill", skill]);
    }
    for agent in agents {
        args.extend(["--agent", agent]);
    }
    args.push(scope);
    args.extend(["--yes", "--json"]);
    let (code, value) = run_in(home, cwd, &args, path);
    assert_eq!(code, 0, "setup add failed: {value}");
    value
}

#[test]
fn clean_dry_run_reports_then_removes_uninstalled_managed_links_and_lock_references() {
    let (home, project, bin) = fixture();
    let source = TempDir::new().unwrap();
    skill(source.path(), "demo", "Managed content");
    add_from_source(
        home.path(),
        project.path(),
        source.path(),
        &["demo"],
        &["dsh"],
        "--global",
        bin.path(),
    );
    let link = home.path().join(".dsh/skills/demo");
    let canonical = home.path().join(".agents/skills/demo");
    assert!(fs::symlink_metadata(&link).is_ok());

    let (code, dry) = run_in(
        home.path(),
        project.path(),
        &["skill", "clean", "--global", "--dry-run", "--json"],
        bin.path(),
    );
    assert_eq!(code, 0, "{dry}");
    assert!(dry["plan"]["actions"]
        .as_array()
        .unwrap()
        .iter()
        .any(|a| a["kind"] == "unlink" && a["skill"] == "demo"));
    assert!(fs::symlink_metadata(&link).is_ok());
    let lock_before: Value = serde_json::from_str(
        &fs::read_to_string(home.path().join(".skillzentrale/lock.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(
        lock_before["skills"]["demo"]["agents"],
        serde_json::json!(["dsh"])
    );

    let (code, cleaned) = run_in(
        home.path(),
        project.path(),
        &["skill", "clean", "--global", "--yes", "--json"],
        bin.path(),
    );
    assert_eq!(code, 0, "{cleaned}");
    assert_eq!(cleaned["result"]["applied"], true);
    assert!(fs::symlink_metadata(&link).is_err());
    assert!(canonical.join("SKILL.md").is_file());
    let lock_after: Value = serde_json::from_str(
        &fs::read_to_string(home.path().join(".skillzentrale/lock.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(
        lock_after["skills"]["demo"]["agents"],
        serde_json::json!([])
    );
}

fn remove_directory_link(path: &Path) {
    let result = if cfg!(windows) {
        fs::remove_dir(path).or_else(|_| fs::remove_file(path))
    } else {
        fs::remove_file(path)
    };
    result.unwrap();
}

#[test]
fn clean_keeps_links_at_a_root_shared_with_an_installed_agent() {
    let (home, project, bin) = fixture();
    let shared = home.path().join("shared-skills");
    for (id, name, command) in [("alpha", "Alpha", Some("alpha")), ("beta", "Beta", None)] {
        let mut args = vec![
            "agent",
            "add",
            id,
            "--name",
            name,
            "--global-root",
            shared.to_str().unwrap(),
            "--json",
        ];
        if let Some(command) = command {
            args.extend(["--command", command]);
        }
        let (code, added) = run_in(home.path(), project.path(), &args, bin.path());
        assert_eq!(code, 0, "{added}");
    }
    program(bin.path(), "alpha");
    let source = TempDir::new().unwrap();
    skill(source.path(), "demo", "Shared");
    add_from_source(
        home.path(),
        project.path(),
        source.path(),
        &["demo"],
        &["alpha", "beta"],
        "--global",
        bin.path(),
    );
    let link = shared.join("demo");

    let (code, cleaned) = run_in(
        home.path(),
        project.path(),
        &["skill", "clean", "--global", "--yes", "--json"],
        bin.path(),
    );
    assert_eq!(code, 0, "{cleaned}");
    assert!(fs::symlink_metadata(&link).is_ok());
    let lock: Value = serde_json::from_str(
        &fs::read_to_string(home.path().join(".skillzentrale/lock.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(
        lock["skills"]["demo"]["agents"],
        serde_json::json!(["alpha", "beta"])
    );
}

#[test]
fn clean_restores_locked_links_and_reports_missing_entities_without_forgetting_installed_agents() {
    let (home, project, bin) = fixture();
    program(bin.path(), "dsh");
    let source = TempDir::new().unwrap();
    skill(source.path(), "demo", "Installed");
    add_from_source(
        home.path(),
        project.path(),
        source.path(),
        &["demo"],
        &["dsh"],
        "--global",
        bin.path(),
    );
    let link = home.path().join(".dsh/skills/demo");
    let canonical = home.path().join(".agents/skills/demo");
    remove_directory_link(&link);

    let (code, restored) = run_in(
        home.path(),
        project.path(),
        &["skill", "clean", "--global", "--yes", "--json"],
        bin.path(),
    );
    assert_eq!(code, 0, "{restored}");
    assert!(fs::symlink_metadata(&link).is_ok());
    assert_eq!(
        restored["result"]["restored_links"]
            .as_array()
            .unwrap()
            .len(),
        1
    );

    fs::remove_dir_all(&canonical).unwrap();
    let (code, broken) = run_in(
        home.path(),
        project.path(),
        &["skill", "clean", "--global", "--yes", "--json"],
        bin.path(),
    );
    assert_eq!(code, 0, "{broken}");
    assert!(fs::symlink_metadata(&link).is_err(), "{broken}");
    assert!(broken["result"]["unresolved"]
        .as_array()
        .unwrap()
        .iter()
        .any(|u| u["code"] == "MISSING_ENTITY" && u["skill"] == "demo" && u["agent"] == "dsh"));
    let lock: Value = serde_json::from_str(
        &fs::read_to_string(home.path().join(".skillzentrale/lock.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(lock["skills"]["demo"]["agents"], serde_json::json!(["dsh"]));
}

#[test]
fn clean_never_removes_unmanaged_directories_or_canonical_entities() {
    let (home, project, bin) = fixture();
    let canonical = skill(&home.path().join(".agents/skills"), "demo", "Canonical");
    let unmanaged = skill(&home.path().join(".dsh/skills"), "demo", "Local copy");

    let (code, cleaned) = run_in(
        home.path(),
        project.path(),
        &["skill", "clean", "--global", "--yes", "--json"],
        bin.path(),
    );
    assert_eq!(code, 0, "{cleaned}");
    assert_eq!(cleaned["result"]["applied"], true);
    assert!(canonical.join("SKILL.md").is_file());
    assert!(unmanaged.join("SKILL.md").is_file());
    assert!(fs::read_to_string(unmanaged.join("SKILL.md"))
        .unwrap()
        .contains("Local copy"));
}

#[test]
fn clean_operates_on_the_requested_project_scope() {
    let (home, project, bin) = fixture();
    let (code, added) = run_in(
        home.path(),
        project.path(),
        &[
            "agent",
            "add",
            "pagent",
            "--name",
            "Project Agent",
            "--project-root",
            "pskills",
            "--json",
        ],
        bin.path(),
    );
    assert_eq!(code, 0, "{added}");
    let source = TempDir::new().unwrap();
    skill(source.path(), "demo", "Project");
    add_from_source(
        home.path(),
        project.path(),
        source.path(),
        &["demo"],
        &["pagent"],
        "--project",
        bin.path(),
    );
    let link = project.path().join("pskills/demo");
    assert!(fs::symlink_metadata(&link).is_ok());

    let (code, cleaned) = run_in(
        home.path(),
        project.path(),
        &["skill", "clean", "--project", "--yes", "--json"],
        bin.path(),
    );
    assert_eq!(code, 0, "{cleaned}");
    assert!(fs::symlink_metadata(&link).is_err());
    assert!(project
        .path()
        .join(".agents/skills/demo/SKILL.md")
        .is_file());
    let lock: Value = serde_json::from_str(
        &fs::read_to_string(project.path().join("skillzentrale-lock.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(lock["skills"]["demo"]["agents"], serde_json::json!([]));
}

#[test]
fn add_all_installs_every_source_skill_and_overwrites_different_same_name_entities() {
    let (home, project, bin) = fixture();
    program(bin.path(), "dsh");
    let source = TempDir::new().unwrap();
    skill(source.path(), "alpha", "New alpha");
    skill(source.path(), "beta", "Beta");
    skill(&source.path().join("nested"), "gamma", "Gamma");
    let canonical = home.path().join(".agents/skills");
    skill(&canonical, "alpha", "Old alpha");

    let (code, preview) = run_in(
        home.path(),
        project.path(),
        &[
            "skill",
            "add",
            source.path().to_str().unwrap(),
            "--all",
            "-a",
            "dsh",
            "-g",
            "--dry-run",
            "--json",
        ],
        bin.path(),
    );
    assert_eq!(code, 0, "{preview}");
    let overwrite = preview["plan"]["actions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["kind"] == "overwrite_entity" && a["skill"] == "alpha")
        .unwrap();
    assert_eq!(overwrite["old_sha256"].as_str().unwrap().len(), 64);
    assert_eq!(overwrite["new_sha256"].as_str().unwrap().len(), 64);
    assert_ne!(overwrite["old_sha256"], overwrite["new_sha256"]);
    assert!(fs::read_to_string(canonical.join("alpha/SKILL.md"))
        .unwrap()
        .contains("Old alpha"));

    let (code, added) = run_in(
        home.path(),
        project.path(),
        &[
            "skill",
            "add",
            source.path().to_str().unwrap(),
            "--all",
            "-a",
            "dsh",
            "-g",
            "-y",
            "--json",
        ],
        bin.path(),
    );
    assert_eq!(code, 0, "{added}");
    assert_eq!(added["result"]["applied"], true);
    assert!(fs::read_to_string(canonical.join("alpha/SKILL.md"))
        .unwrap()
        .contains("New alpha"));
    assert!(canonical.join("beta/SKILL.md").is_file());
    assert!(canonical.join("gamma/SKILL.md").is_file());
    for name in ["alpha", "beta", "gamma"] {
        assert!(fs::symlink_metadata(home.path().join(".dsh/skills").join(name)).is_ok());
    }
    let lock: Value = serde_json::from_str(
        &fs::read_to_string(home.path().join(".skillzentrale/lock.json")).unwrap(),
    )
    .unwrap();
    for name in ["alpha", "beta", "gamma"] {
        assert_eq!(lock["skills"][name]["agents"], serde_json::json!(["dsh"]));
    }
}

#[test]
fn add_all_skip_existing_preserves_any_same_name_entity_or_target_item() {
    let (home, project, bin) = fixture();
    let old = TempDir::new().unwrap();
    skill(old.path(), "alpha", "Old managed alpha");
    add_from_source(
        home.path(),
        project.path(),
        old.path(),
        &["alpha"],
        &["dsh"],
        "--global",
        bin.path(),
    );
    let unmanaged = skill(
        &home.path().join(".dsh/skills"),
        "beta",
        "Unmanaged Agent beta",
    );
    let source = TempDir::new().unwrap();
    skill(source.path(), "alpha", "New alpha");
    skill(source.path(), "beta", "New beta");
    skill(source.path(), "gamma", "New gamma");

    let (code, added) = run_in(
        home.path(),
        project.path(),
        &[
            "skill",
            "add",
            source.path().to_str().unwrap(),
            "--all",
            "--skip-existing",
            "--agent",
            "dsh",
            "--global",
            "--yes",
            "--json",
        ],
        bin.path(),
    );
    assert_eq!(code, 0, "{added}");
    assert_eq!(
        added["result"]["skipped"],
        serde_json::json!(["alpha", "beta"])
    );
    assert_eq!(added["result"]["skills"], serde_json::json!(["gamma"]));
    let canonical = home.path().join(".agents/skills");
    assert!(fs::read_to_string(canonical.join("alpha/SKILL.md"))
        .unwrap()
        .contains("Old managed alpha"));
    assert!(!canonical.join("beta").exists());
    assert!(fs::read_to_string(unmanaged.join("SKILL.md"))
        .unwrap()
        .contains("Unmanaged Agent beta"));
    assert!(canonical.join("gamma/SKILL.md").is_file());
    assert!(fs::symlink_metadata(home.path().join(".dsh/skills/gamma")).is_ok());
}

#[test]
fn add_list_filters_source_without_writing_and_rejects_install_only_flags() {
    let (home, project, bin) = fixture();
    let source = TempDir::new().unwrap();
    skill(source.path(), "alpha", "Alpha");
    skill(source.path(), "beta", "Beta");
    skill(&source.path().join("nested"), "gamma", "Gamma");

    let (code, listed) = run_in(
        home.path(),
        project.path(),
        &[
            "skill",
            "add",
            source.path().to_str().unwrap(),
            "--list",
            "--exclude",
            "a*,beta",
            "--json",
        ],
        bin.path(),
    );
    assert_eq!(code, 0, "{listed}");
    let available = listed["result"]["available"].as_array().unwrap();
    assert_eq!(available.len(), 1, "{listed}");
    assert_eq!(available[0]["name"], "gamma");
    assert_eq!(available[0]["path"], "nested/gamma");
    assert_eq!(available[0]["description"], "Test skill");
    assert!(!home.path().join(".agents").exists());
    assert!(!home.path().join(".skillzentrale").exists());

    let (code, empty) = run_in(
        home.path(),
        project.path(),
        &[
            "skill",
            "add",
            source.path().to_str().unwrap(),
            "--list",
            "--exclude",
            "*",
            "--json",
        ],
        bin.path(),
    );
    assert_eq!(code, 0, "{empty}");
    assert_eq!(empty["result"]["available"], serde_json::json!([]));

    let (code, conflict) = run_in(
        home.path(),
        project.path(),
        &[
            "skill",
            "add",
            source.path().to_str().unwrap(),
            "--list",
            "--skip-existing",
            "--json",
        ],
        bin.path(),
    );
    assert_ne!(code, 0);
    assert_eq!(conflict["error"]["code"], "LIST_ARGUMENT_CONFLICT");
}

#[test]
fn add_exclude_filters_all_install_and_conflicts_with_explicit_selection() {
    let (home, project, bin) = fixture();
    let source = TempDir::new().unwrap();
    skill(source.path(), "alpha", "Alpha");
    skill(source.path(), "beta", "Beta");
    let (code, added) = run_in(
        home.path(),
        project.path(),
        &[
            "skill",
            "add",
            source.path().to_str().unwrap(),
            "--all",
            "--exclude",
            "a*",
            "--agent",
            "dsh",
            "--global",
            "--yes",
            "--json",
        ],
        bin.path(),
    );
    assert_eq!(code, 0, "{added}");
    assert!(!home.path().join(".agents/skills/alpha").exists());
    assert!(home.path().join(".agents/skills/beta/SKILL.md").is_file());

    let (code, explicit_conflict) = run_in(
        home.path(),
        project.path(),
        &[
            "skill",
            "add",
            source.path().to_str().unwrap(),
            "--skill",
            "alpha",
            "--exclude",
            "alpha",
            "--agent",
            "dsh",
            "--global",
            "--yes",
            "--json",
        ],
        bin.path(),
    );
    assert_ne!(code, 0);
    assert_eq!(explicit_conflict["error"]["code"], "SELECTION_CONFLICT");

    let (code, selection_conflict) = run_in(
        home.path(),
        project.path(),
        &[
            "skill",
            "add",
            source.path().to_str().unwrap(),
            "--all",
            "--skill",
            "beta",
            "--agent",
            "dsh",
            "--global",
            "--yes",
            "--json",
        ],
        bin.path(),
    );
    assert_ne!(code, 0);
    assert_eq!(selection_conflict["error"]["code"], "SELECTION_CONFLICT");

    let (home2, project2, bin2) = fixture();
    let (code, noop) = run_in(
        home2.path(),
        project2.path(),
        &[
            "skill",
            "add",
            source.path().to_str().unwrap(),
            "--all",
            "--exclude",
            "*",
            "--agent",
            "dsh",
            "--global",
            "--yes",
            "--json",
        ],
        bin2.path(),
    );
    assert_eq!(code, 0, "{noop}");
    assert_eq!(noop["result"]["skills"], serde_json::json!([]));
    assert!(!home2.path().join(".agents").exists());

    let (home3, project3, bin3) = fixture();
    let (code, multi) = run_in(
        home3.path(),
        project3.path(),
        &[
            "skill",
            "add",
            source.path().to_str().unwrap(),
            "--skill",
            "alpha",
            "beta",
            "-a",
            "dsh",
            "-g",
            "-y",
            "--json",
        ],
        bin3.path(),
    );
    assert_eq!(code, 0, "{multi}");
    assert!(home3.path().join(".agents/skills/alpha/SKILL.md").is_file());
    assert!(home3.path().join(".agents/skills/beta/SKILL.md").is_file());
}

#[test]
fn add_all_rejects_invalid_and_duplicate_sources_before_writing() {
    let (home, project, bin) = fixture();
    let invalid = TempDir::new().unwrap();
    let bad = invalid.path().join("bad");
    fs::create_dir_all(&bad).unwrap();
    fs::write(bad.join("SKILL.md"), "not frontmatter").unwrap();
    let (code, failed) = run_in(
        home.path(),
        project.path(),
        &[
            "skill",
            "add",
            invalid.path().to_str().unwrap(),
            "--all",
            "--agent",
            "dsh",
            "--global",
            "--yes",
            "--json",
        ],
        bin.path(),
    );
    assert_ne!(code, 0);
    assert_eq!(failed["error"]["code"], "INVALID_SKILL");
    assert!(!home.path().join(".agents").exists());

    let duplicate = TempDir::new().unwrap();
    skill(&duplicate.path().join("one"), "demo", "One");
    skill(&duplicate.path().join("two"), "demo", "Two");
    let (code, failed) = run_in(
        home.path(),
        project.path(),
        &[
            "skill",
            "add",
            duplicate.path().to_str().unwrap(),
            "--all",
            "--agent",
            "dsh",
            "--global",
            "--yes",
            "--json",
        ],
        bin.path(),
    );
    assert_ne!(code, 0);
    assert_eq!(failed["error"]["code"], "AMBIGUOUS_SKILL");
    assert!(!home.path().join(".agents").exists());
}

#[test]
fn add_all_is_atomic_when_an_unmanaged_agent_target_blocks_one_skill() {
    let (home, project, bin) = fixture();
    let source = TempDir::new().unwrap();
    skill(source.path(), "alpha", "New alpha");
    skill(source.path(), "beta", "New beta");
    let canonical = skill(&home.path().join(".agents/skills"), "alpha", "Old alpha");
    let blocked = skill(
        &home.path().join(".dsh/skills"),
        "alpha",
        "Agent-local alpha",
    );
    let (code, failed) = run_in(
        home.path(),
        project.path(),
        &[
            "skill",
            "add",
            source.path().to_str().unwrap(),
            "--all",
            "--agent",
            "dsh",
            "--global",
            "--yes",
            "--json",
        ],
        bin.path(),
    );
    assert_ne!(code, 0);
    assert_eq!(failed["error"]["code"], "CONFLICT");
    assert!(fs::read_to_string(canonical.join("SKILL.md"))
        .unwrap()
        .contains("Old alpha"));
    assert!(fs::read_to_string(blocked.join("SKILL.md"))
        .unwrap()
        .contains("Agent-local alpha"));
    assert!(!home.path().join(".agents/skills/beta").exists());
    assert!(!home.path().join(".skillzentrale/lock.json").exists());
}

#[test]
fn human_scan_and_show_follow_the_same_installed_and_project_filtering() {
    let (home, project, bin) = fixture();
    program(bin.path(), "dsh");
    fs::create_dir_all(home.path().join(".dsh/skills")).unwrap();
    fs::create_dir_all(home.path().join(".claude")).unwrap();

    let (code, scan) = run_raw_in(home.path(), project.path(), &["agent", "scan"], bin.path());
    assert_eq!(code, 0);
    assert!(scan.contains("| dsh"), "{scan}");
    assert!(!scan.contains("claude-code"), "{scan}");
    assert!(!scan.contains("| project"), "{scan}");

    let (code, full) = run_raw_in(
        home.path(),
        project.path(),
        &["agent", "scan", "--all"],
        bin.path(),
    );
    assert_eq!(code, 0);
    assert!(full.contains("claude-code"), "{full}");
    assert!(full.contains("configuration_only"), "{full}");
    assert!(!full.contains("| project"), "{full}");

    let (code, show) = run_raw_in(
        home.path(),
        project.path(),
        &["agent", "show", "dsh"],
        bin.path(),
    );
    assert_eq!(code, 0);
    assert!(show.contains("[global]"), "{show}");
    assert!(!show.contains("[project]"), "{show}");

    let (code, explicit) = run_raw_in(
        home.path(),
        project.path(),
        &["agent", "show", "dsh", "--project"],
        bin.path(),
    );
    assert_eq!(code, 0);
    assert!(
        explicit.contains("No project-scope content in this directory."),
        "{explicit}"
    );
}

#[test]
fn human_add_preview_shows_overwrite_hashes_and_skipped_items() {
    let (home, project, bin) = fixture();
    let source = TempDir::new().unwrap();
    skill(source.path(), "alpha", "New alpha");
    skill(source.path(), "beta", "New beta");
    skill(&home.path().join(".agents/skills"), "alpha", "Old alpha");

    let (code, preview) = run_raw_in(
        home.path(),
        project.path(),
        &[
            "skill",
            "add",
            source.path().to_str().unwrap(),
            "--all",
            "-a",
            "dsh",
            "-g",
            "--dry-run",
        ],
        bin.path(),
    );
    assert_eq!(code, 0, "{preview}");
    assert!(preview.contains("OLD SHA256"), "{preview}");
    assert!(preview.contains("NEW SHA256"), "{preview}");
    assert!(preview.contains("overwrite_entity"), "{preview}");
    assert!(preview.contains("Dry run: no changes made."), "{preview}");

    let (code, skipped) = run_raw_in(
        home.path(),
        project.path(),
        &[
            "skill",
            "add",
            source.path().to_str().unwrap(),
            "--all",
            "--skip-existing",
            "-a",
            "dsh",
            "-g",
            "--dry-run",
        ],
        bin.path(),
    );
    assert_eq!(code, 0, "{skipped}");
    assert!(skipped.contains("SKIPPED"), "{skipped}");
    assert!(skipped.contains("skip_existing"), "{skipped}");
    assert!(skipped.contains("alpha"), "{skipped}");
}

#[test]
fn clean_agent_filter_only_removes_the_selected_agents_separate_root() {
    let (home, project, bin) = fixture();
    for (id, root) in [("alpha", "alpha-skills"), ("beta", "beta-skills")] {
        let root_path = home.path().join(root);
        let (code, added) = run_in(
            home.path(),
            project.path(),
            &[
                "agent",
                "add",
                id,
                "--name",
                id,
                "--global-root",
                root_path.to_str().unwrap(),
                "--json",
            ],
            bin.path(),
        );
        assert_eq!(code, 0, "{added}");
    }
    let source = TempDir::new().unwrap();
    skill(source.path(), "demo", "Selected cleanup");
    add_from_source(
        home.path(),
        project.path(),
        source.path(),
        &["demo"],
        &["alpha", "beta"],
        "--global",
        bin.path(),
    );
    let alpha_link = home.path().join("alpha-skills/demo");
    let beta_link = home.path().join("beta-skills/demo");

    let (code, cleaned) = run_in(
        home.path(),
        project.path(),
        &[
            "skill", "clean", "--agent", "alpha", "--global", "--yes", "--json",
        ],
        bin.path(),
    );
    assert_eq!(code, 0, "{cleaned}");
    assert!(fs::symlink_metadata(&alpha_link).is_err());
    assert!(fs::symlink_metadata(&beta_link).is_ok());
    let lock: Value = serde_json::from_str(
        &fs::read_to_string(home.path().join(".skillzentrale/lock.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(
        lock["skills"]["demo"]["agents"],
        serde_json::json!(["beta"])
    );
}

#[cfg_attr(windows, allow(clippy::permissions_set_readonly_false))]
#[test]
fn add_all_rolls_back_overwrites_links_and_new_entities_when_lock_write_fails() {
    let (home, project, bin) = fixture();
    let old = TempDir::new().unwrap();
    skill(old.path(), "alpha", "Old alpha");
    add_from_source(
        home.path(),
        project.path(),
        old.path(),
        &["alpha"],
        &["dsh"],
        "--global",
        bin.path(),
    );
    let canonical = home.path().join(".agents/skills/alpha");
    let beta = home.path().join(".agents/skills/beta");
    let beta_link = home.path().join(".dsh/skills/beta");
    let lock_path = home.path().join(".skillzentrale/lock.json");
    #[cfg(unix)]
    let lock_parent = lock_path.parent().unwrap();
    #[cfg(windows)]
    {
        let mut permissions = fs::metadata(&lock_path).unwrap().permissions();
        permissions.set_readonly(true);
        fs::set_permissions(&lock_path, permissions).unwrap();
    }
    #[cfg(unix)]
    {
        let mut permissions = fs::metadata(lock_parent).unwrap().permissions();
        permissions.set_mode(0o555);
        fs::set_permissions(lock_parent, permissions).unwrap();
    }

    let source = TempDir::new().unwrap();
    skill(source.path(), "alpha", "New alpha");
    skill(source.path(), "beta", "New beta");
    let (code, failed) = run_in(
        home.path(),
        project.path(),
        &[
            "skill",
            "add",
            source.path().to_str().unwrap(),
            "--all",
            "--agent",
            "dsh",
            "--global",
            "--yes",
            "--json",
        ],
        bin.path(),
    );
    #[cfg(windows)]
    {
        let mut permissions = fs::metadata(&lock_path).unwrap().permissions();
        permissions.set_readonly(false);
        fs::set_permissions(&lock_path, permissions).unwrap();
    }
    #[cfg(unix)]
    {
        let mut permissions = fs::metadata(lock_parent).unwrap().permissions();
        permissions.set_mode(0o755);
        fs::set_permissions(lock_parent, permissions).unwrap();
    }

    assert_ne!(code, 0, "{failed}");
    assert_eq!(failed["error"]["code"], "PARTIAL_FAILURE");
    assert!(fs::read_to_string(canonical.join("SKILL.md"))
        .unwrap()
        .contains("Old alpha"));
    assert!(!beta.exists());
    assert!(fs::symlink_metadata(&beta_link).is_err());
    assert!(fs::symlink_metadata(home.path().join(".dsh/skills/alpha")).is_ok());
    let lock: Value = serde_json::from_str(&fs::read_to_string(&lock_path).unwrap()).unwrap();
    assert_eq!(
        lock["skills"]["alpha"]["agents"],
        serde_json::json!(["dsh"])
    );
    assert!(lock["skills"].get("beta").is_none());
}

#[test]
fn add_all_does_not_plan_an_overwrite_for_identical_canonical_content() {
    let (home, project, bin) = fixture();
    let source = TempDir::new().unwrap();
    skill(source.path(), "alpha", "Same");
    skill(source.path(), "beta", "New");
    skill(&home.path().join(".agents/skills"), "alpha", "Same");
    let (code, preview) = run_in(
        home.path(),
        project.path(),
        &[
            "skill",
            "add",
            source.path().to_str().unwrap(),
            "--all",
            "--agent",
            "dsh",
            "--global",
            "--dry-run",
            "--json",
        ],
        bin.path(),
    );
    assert_eq!(code, 0, "{preview}");
    let actions = preview["plan"]["actions"].as_array().unwrap();
    assert!(!actions
        .iter()
        .any(|a| a["kind"] == "overwrite_entity" && a["skill"] == "alpha"));
    assert!(actions
        .iter()
        .any(|a| a["kind"] == "create_entity" && a["skill"] == "beta"));
}

#[test]
fn clean_preserves_a_link_without_lock_ownership_even_when_it_targets_the_store() {
    let (home, project, bin) = fixture();
    let source = TempDir::new().unwrap();
    skill(source.path(), "demo", "Manual link target");
    add_from_source(
        home.path(),
        project.path(),
        source.path(),
        &["demo"],
        &["dsh"],
        "--global",
        bin.path(),
    );
    let link = home.path().join(".dsh/skills/demo");
    fs::remove_file(home.path().join(".skillzentrale/lock.json")).unwrap();

    let (code, cleaned) = run_in(
        home.path(),
        project.path(),
        &["skill", "clean", "--global", "--yes", "--json"],
        bin.path(),
    );
    assert_eq!(code, 0, "{cleaned}");
    assert!(fs::symlink_metadata(&link).is_ok());
    assert!(home.path().join(".agents/skills/demo/SKILL.md").is_file());
    assert_eq!(cleaned["result"]["removed_links"], serde_json::json!([]));
}

#[test]
fn clean_agent_filter_drops_only_the_selected_agents_reference_at_a_shared_root() {
    let (home, project, bin) = fixture();
    let shared = home.path().join("shared-skills");
    for (id, name) in [("alpha", "Alpha"), ("beta", "Beta")] {
        let (code, added) = run_in(
            home.path(),
            project.path(),
            &[
                "agent",
                "add",
                id,
                "--name",
                name,
                "--global-root",
                shared.to_str().unwrap(),
                "--json",
            ],
            bin.path(),
        );
        assert_eq!(code, 0, "{added}");
    }
    let source = TempDir::new().unwrap();
    skill(source.path(), "demo", "Shared root");
    add_from_source(
        home.path(),
        project.path(),
        source.path(),
        &["demo"],
        &["alpha", "beta"],
        "--global",
        bin.path(),
    );

    let (code, cleaned) = run_in(
        home.path(),
        project.path(),
        &[
            "skill", "clean", "--agent", "alpha", "--global", "--yes", "--json",
        ],
        bin.path(),
    );
    assert_eq!(code, 0, "{cleaned}");
    assert!(fs::symlink_metadata(shared.join("demo")).is_err());
    let lock: Value = serde_json::from_str(
        &fs::read_to_string(home.path().join(".skillzentrale/lock.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(
        lock["skills"]["demo"]["agents"],
        serde_json::json!(["beta"])
    );
}

#[test]
fn clean_reports_missing_entity_for_an_uninstalled_agents_broken_managed_link() {
    let (home, project, bin) = fixture();
    let source = TempDir::new().unwrap();
    skill(source.path(), "demo", "Broken");
    add_from_source(
        home.path(),
        project.path(),
        source.path(),
        &["demo"],
        &["dsh"],
        "--global",
        bin.path(),
    );
    let canonical = home.path().join(".agents/skills/demo");
    fs::remove_dir_all(&canonical).unwrap();

    let (code, cleaned) = run_in(
        home.path(),
        project.path(),
        &["skill", "clean", "--global", "--yes", "--json"],
        bin.path(),
    );
    assert_eq!(code, 0, "{cleaned}");
    assert!(fs::symlink_metadata(home.path().join(".dsh/skills/demo")).is_err());
    assert!(cleaned["result"]["unresolved"]
        .as_array()
        .unwrap()
        .iter()
        .any(|issue| issue["code"] == "MISSING_ENTITY"
            && issue["skill"] == "demo"
            && issue["agent"] == "dsh"));
    let lock: Value = serde_json::from_str(
        &fs::read_to_string(home.path().join(".skillzentrale/lock.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(lock["skills"]["demo"]["agents"], serde_json::json!([]));
}

#[test]
fn add_noop_success_paths_still_validate_the_supplied_plan_hash() {
    let (home, project, bin) = fixture();
    let source = TempDir::new().unwrap();
    skill(source.path(), "demo", "Existing");
    let wrong_hash = "0".repeat(64);
    let (code, excluded) = run_in(
        home.path(),
        project.path(),
        &[
            "skill",
            "add",
            source.path().to_str().unwrap(),
            "--all",
            "--exclude",
            "*",
            "--agent",
            "dsh",
            "--global",
            "--yes",
            "--plan-hash",
            &wrong_hash,
            "--json",
        ],
        bin.path(),
    );
    assert_ne!(code, 0);
    assert_eq!(excluded["error"]["code"], "PLAN_MISMATCH");

    skill(&home.path().join(".agents/skills"), "demo", "Existing");
    let (code, skipped) = run_in(
        home.path(),
        project.path(),
        &[
            "skill",
            "add",
            source.path().to_str().unwrap(),
            "--all",
            "--skip-existing",
            "--agent",
            "dsh",
            "--global",
            "--yes",
            "--plan-hash",
            &wrong_hash,
            "--json",
        ],
        bin.path(),
    );
    assert_ne!(code, 0);
    assert_eq!(skipped["error"]["code"], "PLAN_MISMATCH");
    assert!(!home.path().join(".skillzentrale").exists());
}

#[test]
fn add_uses_the_source_directory_name_when_frontmatter_has_a_display_name() {
    let (home, project, bin) = fixture();
    let source = TempDir::new().unwrap();
    let source_skill = source.path().join("qu-ai-wei");
    fs::create_dir_all(&source_skill).unwrap();
    fs::write(
        source_skill.join("SKILL.md"),
        "---\nname: 去AI味\ndescription: Remove AI flavor from prose\n---\n\nBody\n",
    )
    .unwrap();

    let (code, listed) = run_in(
        home.path(),
        project.path(),
        &[
            "skill",
            "add",
            source.path().to_str().unwrap(),
            "--list",
            "--json",
        ],
        bin.path(),
    );
    assert_eq!(code, 0, "{listed}");
    assert_eq!(
        listed["result"]["available"][0]["name"],
        serde_json::json!("qu-ai-wei")
    );

    let (code, added) = run_in(
        home.path(),
        project.path(),
        &[
            "skill",
            "add",
            source.path().to_str().unwrap(),
            "--skill",
            "qu-ai-wei",
            "--agent",
            "dsh",
            "--global",
            "--yes",
            "--json",
        ],
        bin.path(),
    );
    assert_eq!(code, 0, "{added}");
    assert!(home
        .path()
        .join(".agents/skills/qu-ai-wei/SKILL.md")
        .is_file());
    assert_eq!(added["result"]["skills"], serde_json::json!(["qu-ai-wei"]));
    assert!(!home.path().join(".agents/skills/去AI味").exists());
    assert!(
        fs::read_to_string(home.path().join(".agents/skills/qu-ai-wei/SKILL.md"))
            .unwrap()
            .contains("name: 去AI味")
    );

    let (code, installed) = run_in(
        home.path(),
        project.path(),
        &["skill", "list", "--global", "--json"],
        bin.path(),
    );
    assert_eq!(code, 0, "{installed}");
    assert!(installed["result"]["skills"]
        .as_array()
        .unwrap()
        .iter()
        .any(|skill| skill["name"] == "qu-ai-wei" && skill["valid"] == true));
    let lock: Value = serde_json::from_str(
        &fs::read_to_string(home.path().join(".skillzentrale/lock.json")).unwrap(),
    )
    .unwrap();
    assert!(lock["skills"].get("qu-ai-wei").is_some());
    assert!(lock["skills"].get("去AI味").is_none());
}
