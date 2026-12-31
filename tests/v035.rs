use serde_json::Value;
use std::fs;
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
    let out = Command::new(env!("CARGO_BIN_EXE_skillzentrale"))
        .args(args)
        .current_dir(cwd)
        .env("SKILLZENTRALE_HOME", home)
        .env("PATH", test_search_path(path))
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
    let out = Command::new(env!("CARGO_BIN_EXE_skillzentrale"))
        .args(args)
        .current_dir(cwd)
        .env("SKILLZENTRALE_HOME", home)
        .env("PATH", test_search_path(path))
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

fn create_directory_link(target: &Path, link: &Path) {
    #[cfg(windows)]
    {
        if std::os::windows::fs::symlink_dir(target, link).is_ok() {
            return;
        }
        let target = target.display().to_string().replace('\'', "''");
        let link = link.display().to_string().replace('\'', "''");
        let script =
            format!("New-Item -ItemType Junction -Path '{link}' -Target '{target}' | Out-Null");
        let status = Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command", &script])
            .status()
            .expect("powershell starts");
        assert!(status.success());
    }
    #[cfg(not(windows))]
    {
        std::os::unix::fs::symlink(target, link).unwrap();
    }
}

fn is_link(path: &Path) -> bool {
    fs::symlink_metadata(path)
        .map(|meta| meta.file_type().is_symlink())
        .unwrap_or(false)
}

fn names(value: &Value) -> Vec<String> {
    let mut names: Vec<String> = value
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item.as_str().unwrap().to_string())
        .collect();
    names.sort();
    names
}

#[test]
fn adopt_all_migrates_valid_skills_skips_conflicts_and_backfills_ownership() {
    let (home, project, bin) = fixture();
    let dsh = home.path().join(".dsh/skills");
    let store = home.path().join(".agents/skills");
    skill(&dsh, "fresh", "Fresh content");
    skill(&store, "same", "Same content");
    skill(&dsh, "same", "Same content");
    let managed = skill(&store, "managed", "Managed content");
    create_directory_link(&managed, &dsh.join("managed"));
    skill(&dsh, "conflict", "Agent version");
    let conflict_canonical = skill(&store, "conflict", "Canonical version");
    let invalid = dsh.join("invalid");
    fs::create_dir_all(&invalid).unwrap();
    fs::write(invalid.join("SKILL.md"), "not frontmatter").unwrap();
    fs::create_dir_all(dsh.join("notes")).unwrap();
    fs::write(dsh.join("README.txt"), "not a skill").unwrap();
    skill(&dsh, ".hidden", "Hidden");
    let external = TempDir::new().unwrap();
    let external_skill = skill(external.path(), "external", "External");
    create_directory_link(&external_skill, &dsh.join("external"));

    let (code, dry) = run_in(
        home.path(),
        project.path(),
        &[
            "skill",
            "adopt",
            "--from-agent",
            "dsh",
            "--all",
            "--global",
            "--dry-run",
            "--json",
        ],
        bin.path(),
    );
    assert_eq!(code, 0, "{dry}");
    let actions = dry["plan"]["actions"].as_array().unwrap();
    assert!(actions
        .iter()
        .any(|action| action["kind"] == "adopt_entity" && action["skill"] == "fresh"));
    assert!(actions
        .iter()
        .any(|action| action["kind"] == "link" && action["skill"] == "same"));
    assert!(actions
        .iter()
        .any(|action| action["kind"] == "record_ownership" && action["skill"] == "managed"));
    let skipped_codes: Vec<&str> = dry["plan"]["skipped"]
        .as_array()
        .unwrap()
        .iter()
        .map(|action| action["status"].as_str().unwrap())
        .collect();
    assert!(skipped_codes.contains(&"CONFLICT"));
    assert!(skipped_codes.contains(&"INVALID_SKILL"));
    assert!(skipped_codes.contains(&"UNMANAGED_LINK"));
    assert!(!store.join("fresh").exists());
    assert!(!is_link(&dsh.join("fresh")));
    assert!(!home.path().join(".skillzentrale/lock.json").exists());

    let (code, adopted) = run_in(
        home.path(),
        project.path(),
        &[
            "skill",
            "adopt",
            "--from-agent",
            "dsh",
            "--all",
            "--global",
            "--yes",
            "--json",
        ],
        bin.path(),
    );
    assert_eq!(code, 0, "{adopted}");
    assert_eq!(adopted["result"]["applied"], true);
    assert_eq!(
        names(&adopted["result"]["adopted"]),
        ["fresh".to_string(), "same".to_string()]
    );
    assert_eq!(
        names(&adopted["result"]["already_managed"]),
        ["managed".to_string()]
    );
    assert_eq!(adopted["result"]["ignored_count"], 3);
    let skipped = adopted["result"]["skipped"].as_array().unwrap();
    assert!(skipped
        .iter()
        .any(|item| item["skill"] == "conflict" && item["code"] == "CONFLICT"));
    assert!(skipped
        .iter()
        .any(|item| item["skill"] == "invalid" && item["code"] == "INVALID_SKILL"));
    assert!(skipped
        .iter()
        .any(|item| item["skill"] == "external" && item["code"] == "UNMANAGED_LINK"));

    assert!(is_link(&dsh.join("fresh")));
    assert!(store.join("fresh/SKILL.md").is_file());
    assert!(is_link(&dsh.join("same")));
    assert!(is_link(&dsh.join("managed")));
    assert!(!is_link(&dsh.join("conflict")));
    assert!(fs::read_to_string(dsh.join("conflict/SKILL.md"))
        .unwrap()
        .contains("Agent version"));
    assert!(fs::read_to_string(conflict_canonical.join("SKILL.md"))
        .unwrap()
        .contains("Canonical version"));
    assert!(!is_link(&invalid));
    assert!(is_link(&dsh.join("external")));
    assert!(external_skill.join("SKILL.md").is_file());

    let lock: Value = serde_json::from_str(
        &fs::read_to_string(home.path().join(".skillzentrale/lock.json")).unwrap(),
    )
    .unwrap();
    for name in ["fresh", "same", "managed"] {
        assert_eq!(lock["skills"][name]["agents"], serde_json::json!(["dsh"]));
        assert_eq!(lock["skills"][name]["commit"], Value::Null);
        assert_eq!(lock["skills"][name]["git_ref"], Value::Null);
        assert!(lock["skills"][name]["source"].as_str().is_some());
        assert_eq!(lock["skills"][name]["sha256"].as_str().unwrap().len(), 64);
    }
    assert!(lock["skills"].get("conflict").is_none());
}

#[test]
fn adopt_all_preserves_existing_lock_metadata_while_adding_agent_and_current_hash() {
    let (home, project, bin) = fixture();
    let dsh = home.path().join(".dsh/skills");
    let store = home.path().join(".agents/skills");
    let canonical = skill(&store, "demo", "Managed content");
    create_directory_link(&canonical, &dsh.join("demo"));
    let state = home.path().join(".skillzentrale");
    fs::create_dir_all(&state).unwrap();
    let commit = "a".repeat(40);
    let old_hash = "0".repeat(64);
    fs::write(
        state.join("lock.json"),
        serde_json::to_vec_pretty(&serde_json::json!({
            "version": 1,
            "skills": {
                "demo": {
                    "source": "https://example.invalid/repo.git",
                    "git_ref": "main",
                    "commit": commit,
                    "sha256": old_hash,
                    "skill_path": "skills/demo",
                    "agents": ["other-agent"]
                }
            }
        }))
        .unwrap(),
    )
    .unwrap();

    let (code, result) = run_in(
        home.path(),
        project.path(),
        &[
            "skill",
            "adopt",
            "--from-agent",
            "dsh",
            "--all",
            "--global",
            "--yes",
            "--json",
        ],
        bin.path(),
    );
    assert_eq!(code, 0, "{result}");
    assert_eq!(result["result"]["adopted"], serde_json::json!([]));
    assert_eq!(
        result["result"]["already_managed"],
        serde_json::json!(["demo"])
    );
    assert_eq!(
        result["result"]["ownership_recorded"],
        serde_json::json!(["demo"])
    );
    let lock: Value =
        serde_json::from_str(&fs::read_to_string(state.join("lock.json")).unwrap()).unwrap();
    let entry = &lock["skills"]["demo"];
    assert_eq!(entry["source"], "https://example.invalid/repo.git");
    assert_eq!(entry["git_ref"], "main");
    assert_eq!(entry["commit"], commit);
    assert_eq!(entry["skill_path"], "skills/demo");
    assert_eq!(entry["agents"], serde_json::json!(["dsh", "other-agent"]));
    assert_ne!(entry["sha256"], old_hash);
    assert_eq!(entry["sha256"].as_str().unwrap().len(), 64);
}

#[test]
fn adopt_all_requires_unambiguous_selection_and_handles_root_boundaries() {
    let (home, project, bin) = fixture();
    let (code, missing_selection) = run_in(
        home.path(),
        project.path(),
        &[
            "skill",
            "adopt",
            "--from-agent",
            "dsh",
            "--global",
            "--yes",
            "--json",
        ],
        bin.path(),
    );
    assert_ne!(code, 0);
    assert_eq!(missing_selection["error"]["code"], "SKILL_REQUIRED");
    let (code, conflicting_selection) = run_in(
        home.path(),
        project.path(),
        &[
            "skill",
            "adopt",
            "demo",
            "--from-agent",
            "dsh",
            "--all",
            "--global",
            "--yes",
            "--json",
        ],
        bin.path(),
    );
    assert_ne!(code, 0);
    assert_eq!(conflicting_selection["error"]["code"], "SELECTION_CONFLICT");

    let store = home.path().join(".agents/skills");
    let canonical = skill(&store, "demo", "Canonical");
    let (code, added) = run_in(
        home.path(),
        project.path(),
        &[
            "agent",
            "add",
            "same-root",
            "--name",
            "Same Root",
            "--global-root",
            store.to_str().unwrap(),
            "--json",
        ],
        bin.path(),
    );
    assert_eq!(code, 0, "{added}");
    let (code, same_root) = run_in(
        home.path(),
        project.path(),
        &[
            "skill",
            "adopt",
            "--from-agent",
            "same-root",
            "--all",
            "--global",
            "--yes",
            "--json",
        ],
        bin.path(),
    );
    assert_eq!(code, 0, "{same_root}");
    assert_eq!(same_root["result"]["adopted"], serde_json::json!([]));
    assert_eq!(same_root["result"]["reason"], "root_is_canonical_store");
    assert!(!is_link(&canonical));

    let missing_root = home.path().join("missing-root");
    let (code, added) = run_in(
        home.path(),
        project.path(),
        &[
            "agent",
            "add",
            "missing-root",
            "--name",
            "Missing Root",
            "--global-root",
            missing_root.to_str().unwrap(),
            "--json",
        ],
        bin.path(),
    );
    assert_eq!(code, 0, "{added}");
    let (code, missing) = run_in(
        home.path(),
        project.path(),
        &[
            "skill",
            "adopt",
            "--from-agent",
            "missing-root",
            "--all",
            "--global",
            "--yes",
            "--json",
        ],
        bin.path(),
    );
    assert_ne!(code, 0);
    assert_eq!(missing["error"]["code"], "AGENT_ROOT_NOT_FOUND");

    let empty_root = home.path().join("empty-root");
    fs::create_dir_all(&empty_root).unwrap();
    let (code, added) = run_in(
        home.path(),
        project.path(),
        &[
            "agent",
            "add",
            "empty-root",
            "--name",
            "Empty Root",
            "--global-root",
            empty_root.to_str().unwrap(),
            "--json",
        ],
        bin.path(),
    );
    assert_eq!(code, 0, "{added}");
    let (code, empty) = run_in(
        home.path(),
        project.path(),
        &[
            "skill",
            "adopt",
            "--from-agent",
            "empty-root",
            "--all",
            "--global",
            "--yes",
            "--json",
        ],
        bin.path(),
    );
    assert_eq!(code, 0, "{empty}");
    assert_eq!(empty["result"]["applied"], true);
    assert_eq!(empty["result"]["adopted"], serde_json::json!([]));
    assert_eq!(empty["result"]["ignored_count"], 0);
}

#[test]
fn adopt_all_rolls_back_skill_moves_and_links_when_lock_write_fails() {
    let (home, project, bin) = fixture();
    let dsh = home.path().join(".dsh/skills");
    skill(&dsh, "alpha", "Alpha content");
    skill(&dsh, "beta", "Beta content");
    fs::write(
        home.path().join(".skillzentrale"),
        "blocks the state directory",
    )
    .unwrap();

    let (code, failed) = run_in(
        home.path(),
        project.path(),
        &[
            "skill",
            "adopt",
            "--from-agent",
            "dsh",
            "--all",
            "--global",
            "--yes",
            "--json",
        ],
        bin.path(),
    );
    assert_ne!(code, 0);
    assert_eq!(failed["error"]["code"], "PARTIAL_FAILURE");
    assert!(!is_link(&dsh.join("alpha")));
    assert!(!is_link(&dsh.join("beta")));
    assert!(fs::read_to_string(dsh.join("alpha/SKILL.md"))
        .unwrap()
        .contains("Alpha content"));
    assert!(fs::read_to_string(dsh.join("beta/SKILL.md"))
        .unwrap()
        .contains("Beta content"));
    assert!(!home.path().join(".agents/skills/alpha").exists());
    assert!(!home.path().join(".agents/skills/beta").exists());
}

#[test]
fn single_adopt_records_lock_ownership_and_backfills_an_existing_managed_link() {
    let (home, project, bin) = fixture();
    let dsh = home.path().join(".dsh/skills");
    skill(&dsh, "demo", "Demo content");
    let (code, adopted) = run_in(
        home.path(),
        project.path(),
        &[
            "skill",
            "adopt",
            "demo",
            "--from-agent",
            "dsh",
            "--global",
            "--yes",
            "--json",
        ],
        bin.path(),
    );
    assert_eq!(code, 0, "{adopted}");
    assert_eq!(adopted["result"]["adopted"], true);
    assert!(is_link(&dsh.join("demo")));
    let lock_path = home.path().join(".skillzentrale/lock.json");
    let lock: Value = serde_json::from_str(&fs::read_to_string(&lock_path).unwrap()).unwrap();
    assert_eq!(lock["skills"]["demo"]["agents"], serde_json::json!(["dsh"]));
    assert_eq!(lock["skills"]["demo"]["commit"], Value::Null);
    assert_eq!(lock["skills"]["demo"]["git_ref"], Value::Null);
    assert_eq!(
        lock["skills"]["demo"]["source"],
        home.path()
            .join(".agents")
            .join("skills")
            .join("demo")
            .display()
            .to_string()
    );

    fs::remove_file(&lock_path).unwrap();
    let (code, backfilled) = run_in(
        home.path(),
        project.path(),
        &[
            "skill",
            "adopt",
            "demo",
            "--from-agent",
            "dsh",
            "--global",
            "--yes",
            "--json",
        ],
        bin.path(),
    );
    assert_eq!(code, 0, "{backfilled}");
    assert_eq!(backfilled["result"]["already_managed"], true);
    assert_eq!(
        backfilled["result"]["ownership_recorded"],
        serde_json::json!(["demo"])
    );
    let lock: Value = serde_json::from_str(&fs::read_to_string(&lock_path).unwrap()).unwrap();
    assert_eq!(lock["skills"]["demo"]["agents"], serde_json::json!(["dsh"]));
}

#[test]
fn adopted_links_are_recognized_as_managed_by_cleanup() {
    let (home, project, bin) = fixture();
    let dsh = home.path().join(".dsh/skills");
    skill(&dsh, "demo", "Adopt then clean");
    let (code, adopted) = run_in(
        home.path(),
        project.path(),
        &[
            "skill",
            "adopt",
            "demo",
            "--from-agent",
            "dsh",
            "--global",
            "--yes",
            "--json",
        ],
        bin.path(),
    );
    assert_eq!(code, 0, "{adopted}");
    assert!(is_link(&dsh.join("demo")));

    let (code, cleaned) = run_in(
        home.path(),
        project.path(),
        &["skill", "clean", "--global", "--yes", "--json"],
        bin.path(),
    );
    assert_eq!(code, 0, "{cleaned}");
    assert!(fs::symlink_metadata(dsh.join("demo")).is_err());
    assert!(home.path().join(".agents/skills/demo/SKILL.md").is_file());
    let lock: Value = serde_json::from_str(
        &fs::read_to_string(home.path().join(".skillzentrale/lock.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(lock["skills"]["demo"]["agents"], serde_json::json!([]));
}

#[test]
fn adopt_all_human_output_lists_adopted_managed_and_skipped_skills() {
    let (home, project, bin) = fixture();
    let dsh = home.path().join(".dsh/skills");
    let store = home.path().join(".agents/skills");
    skill(&dsh, "fresh", "Fresh");
    let managed = skill(&store, "managed", "Managed");
    create_directory_link(&managed, &dsh.join("managed"));
    skill(&store, "conflict", "Canonical");
    skill(&dsh, "conflict", "Agent");
    fs::create_dir_all(dsh.join("notes")).unwrap();

    let (code, output) = run_raw_in(
        home.path(),
        project.path(),
        &[
            "skill",
            "adopt",
            "--from-agent",
            "dsh",
            "--all",
            "--global",
            "--yes",
        ],
        bin.path(),
    );
    assert_eq!(code, 0, "{output}");
    assert!(output.contains("Adopted skills: fresh"), "{output}");
    assert!(output.contains("Already managed: managed"), "{output}");
    assert!(output.contains("SKIPPED"), "{output}");
    assert!(output.contains("conflict"), "{output}");
    assert!(output.contains("CONFLICT"), "{output}");
    assert!(output.contains("Ignored non-skill entries: 1"), "{output}");
    assert!(output.contains("Applied successfully."), "{output}");
}
