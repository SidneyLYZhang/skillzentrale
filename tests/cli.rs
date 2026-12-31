use serde_json::Value;
use std::fs;
use std::path::Path;
use std::process::Command;
use tempfile::TempDir;

fn run(home: &Path, cwd: &Path, args: &[&str]) -> (i32, Value) {
    let out = Command::new(env!("CARGO_BIN_EXE_skillzentrale"))
        .args(args)
        .current_dir(cwd)
        .env("SKILLZENTRALE_HOME", home)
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

fn fixture() -> (TempDir, TempDir) {
    let home = TempDir::new().unwrap();
    let project = TempDir::new().unwrap();
    (home, project)
}

fn skill(root: &Path, name: &str, body: &str) {
    let dir = root.join(name);
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("SKILL.md"),
        format!("---\nname: {name}\ndescription: Test skill\n---\n\n{body}\n"),
    )
    .unwrap();
}

#[test]
fn scan_lists_fixture_agents_without_creating_paths() {
    let (home, project) = fixture();
    fs::create_dir_all(home.path().join(".dsh/skills")).unwrap();
    let (code, json) = run(
        home.path(),
        project.path(),
        &["agent", "scan", "--global", "--all", "--json"],
    );
    assert_eq!(code, 0);
    assert_eq!(json["schema_version"], 1);
    assert_eq!(json["ok"], true);
    let agents = json["result"]["agents"].as_array().unwrap();
    let dsh = agents.iter().find(|a| a["id"] == "dsh").unwrap();
    assert_eq!(dsh["skills_root"]["exists"], true);
    assert!(!home.path().join(".skillzentrale").exists());
}

#[test]
fn add_without_confirmation_changes_nothing() {
    let (home, project) = fixture();
    let src = TempDir::new().unwrap();
    skill(src.path(), "demo", "Hello demo");
    let (code, json) = run(
        home.path(),
        project.path(),
        &[
            "skill",
            "add",
            src.path().to_str().unwrap(),
            "--skill",
            "demo",
            "--agent",
            "dsh",
            "--global",
            "--json",
        ],
    );
    assert_ne!(code, 0);
    assert_eq!(json["ok"], false);
    assert_eq!(json["error"]["code"], "CONFIRMATION_REQUIRED");
    assert!(!home.path().join(".agents/skills/demo").exists());
    assert!(!home.path().join(".dsh/skills/demo").exists());
}

#[test]
fn add_confirmed_shares_one_entity_and_remove_keeps_it() {
    let (home, project) = fixture();
    let src = TempDir::new().unwrap();
    skill(src.path(), "demo", "Hello demo");
    let base = [
        "skill",
        "add",
        src.path().to_str().unwrap(),
        "--skill",
        "demo",
        "--agent",
        "dsh",
        "--global",
        "--json",
    ];
    let (code, plan) = run(
        home.path(),
        project.path(),
        &[&base[..], &["--dry-run"]].concat(),
    );
    assert_eq!(code, 0);
    assert_eq!(plan["ok"], true);
    assert!(plan["plan"]["hash"].as_str().unwrap().len() == 64);
    assert!(!home.path().join(".agents").exists());

    let (code, done) = run(
        home.path(),
        project.path(),
        &[&base[..], &["--yes"]].concat(),
    );
    assert_eq!(code, 0, "{done}");
    assert!(home.path().join(".agents/skills/demo/SKILL.md").is_file());
    let linked = home.path().join(".dsh/skills/demo");
    assert!(
        fs::symlink_metadata(&linked)
            .unwrap()
            .file_type()
            .is_symlink()
            || fs::canonicalize(&linked).unwrap()
                == fs::canonicalize(home.path().join(".agents/skills/demo")).unwrap()
    );

    let (code, removed) = run(
        home.path(),
        project.path(),
        &[
            "skill", "remove", "demo", "--agent", "dsh", "--global", "--yes", "--json",
        ],
    );
    assert_eq!(code, 0, "{removed}");
    assert!(!linked.exists());
    assert!(home.path().join(".agents/skills/demo/SKILL.md").is_file());
}

#[test]
fn conflicting_entity_is_never_overwritten() {
    let (home, project) = fixture();
    let src = TempDir::new().unwrap();
    skill(src.path(), "demo", "Changed content");
    let canonical = home.path().join(".agents/skills");
    skill(&canonical, "demo", "Original content");
    let (code, json) = run(
        home.path(),
        project.path(),
        &[
            "skill",
            "add",
            src.path().to_str().unwrap(),
            "--skill",
            "demo",
            "--agent",
            "dsh",
            "--global",
            "--yes",
            "--json",
        ],
    );
    assert_ne!(code, 0);
    assert_eq!(json["error"]["code"], "CONFLICT");
    assert!(fs::read_to_string(canonical.join("demo/SKILL.md"))
        .unwrap()
        .contains("Original content"));
}

#[test]
fn cli_has_no_creation_or_discovery_commands() {
    let out = Command::new(env!("CARGO_BIN_EXE_skillzentrale"))
        .arg("--help")
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success());
    for absent in ["create", "init", "find", "search", "recommend"] {
        assert!(!text.contains(&format!("  {absent} ")), "{text}");
    }
}

#[test]
fn adopt_deduplicates_and_rejects_conflicting_content() {
    let (home, project) = fixture();
    let origin = home.path().join(".dsh/skills");
    skill(&origin, "demo", "Same bytes");
    let (code, adopted) = run(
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
    );
    assert_eq!(code, 0, "{adopted}");
    assert_eq!(adopted["result"]["adopted"], true);
    assert!(home.path().join(".agents/skills/demo/SKILL.md").is_file());
    let (code, again) = run(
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
    );
    assert_eq!(code, 0, "{again}");
    assert_eq!(again["result"]["already_managed"], true);

    let other = home.path().join(".claude/skills");
    skill(&other, "demo", "Different bytes");
    let (code, conflict) = run(
        home.path(),
        project.path(),
        &[
            "skill",
            "adopt",
            "demo",
            "--from-agent",
            "claude-code",
            "--global",
            "--yes",
            "--json",
        ],
    );
    assert_ne!(code, 0);
    assert_eq!(conflict["error"]["code"], "CONFLICT");
    assert!(fs::read_to_string(other.join("demo/SKILL.md"))
        .unwrap()
        .contains("Different bytes"));
}

#[test]
fn redirect_backs_up_root_and_links_to_new_location() {
    let (home, project) = fixture();
    let root = home.path().join(".dsh/skills");
    skill(&root, "existing", "Keep me");
    let target = TempDir::new().unwrap();
    let new_root = target.path().join("relocated-skills");
    let (code, dry) = run(
        home.path(),
        project.path(),
        &[
            "agent",
            "redirect",
            "dsh",
            new_root.to_str().unwrap(),
            "--global",
            "--dry-run",
            "--json",
        ],
    );
    assert_eq!(code, 0, "{dry}");
    assert!(root.join("existing/SKILL.md").is_file());
    let (code, done) = run(
        home.path(),
        project.path(),
        &[
            "agent",
            "redirect",
            "dsh",
            new_root.to_str().unwrap(),
            "--global",
            "--yes",
            "--json",
        ],
    );
    assert_eq!(code, 0, "{done}");
    assert!(new_root.join("existing/SKILL.md").is_file());
    assert!(root.exists());
    let backup = done["result"]["backup"].as_str().unwrap();
    assert!(Path::new(backup).join("existing/SKILL.md").is_file());
}

fn git_repo(repo: &Path) {
    for args in [
        vec!["init", "-b", "main"],
        vec!["config", "user.name", "Test"],
        vec!["config", "user.email", "test@example.invalid"],
        vec!["config", "commit.gpgsign", "false"],
    ] {
        let ok = Command::new("git")
            .current_dir(repo)
            .args(&args)
            .status()
            .unwrap();
        assert!(ok.success());
    }
}
fn git_commit(repo: &Path, message: &str) {
    for args in [vec!["add", "."], vec!["commit", "-m", message]] {
        let ok = Command::new("git")
            .current_dir(repo)
            .args(&args)
            .status()
            .unwrap();
        assert!(ok.success());
    }
}
fn file_url(repo: &Path) -> String {
    format!("file:///{}", repo.to_str().unwrap().replace('\\', "/"))
}

#[test]
fn sync_restores_pinned_commit_and_update_advances_it() {
    let (home, project) = fixture();
    let repo = TempDir::new().unwrap();
    git_repo(repo.path());
    let source_skills = repo.path().join("skills");
    skill(&source_skills, "demo", "Version one");
    git_commit(repo.path(), "v1");
    let url = file_url(repo.path());
    let (code, added) = run(
        home.path(),
        project.path(),
        &[
            "skill", "add", &url, "--skill", "demo", "--agent", "dsh", "--global", "--yes",
            "--json",
        ],
    );
    assert_eq!(code, 0, "{added}");

    fs::write(
        source_skills.join("demo/SKILL.md"),
        "---\nname: demo\ndescription: Test skill\n---\n\nVersion two\n",
    )
    .unwrap();
    git_commit(repo.path(), "v2");
    let (code, updated) = run(
        home.path(),
        project.path(),
        &["skill", "update", "demo", "--global", "--yes", "--json"],
    );
    assert_eq!(code, 0, "{updated}");
    assert!(
        fs::read_to_string(home.path().join(".agents/skills/demo/SKILL.md"))
            .unwrap()
            .contains("Version two")
    );

    let linked = home.path().join(".dsh/skills/demo");
    if fs::remove_dir(&linked).is_err() {
        fs::remove_file(&linked).unwrap();
    }
    fs::remove_dir_all(home.path().join(".agents/skills/demo")).unwrap();
    let (code, synced) = run(
        home.path(),
        project.path(),
        &["sync", "--global", "--yes", "--json"],
    );
    assert_eq!(code, 0, "{synced}");
    assert!(home.path().join(".agents/skills/demo/SKILL.md").is_file());
    assert!(
        fs::read_to_string(home.path().join(".agents/skills/demo/SKILL.md"))
            .unwrap()
            .contains("Version two")
    );
}

#[test]
fn doctor_detects_local_modification_without_mutating() {
    let (home, project) = fixture();
    let repo = TempDir::new().unwrap();
    git_repo(repo.path());
    skill(&repo.path().join("skills"), "demo", "Original");
    git_commit(repo.path(), "v1");
    let url = file_url(repo.path());
    let (code, added) = run(
        home.path(),
        project.path(),
        &[
            "skill", "add", &url, "--skill", "demo", "--agent", "dsh", "--global", "--yes",
            "--json",
        ],
    );
    assert_eq!(code, 0, "{added}");
    fs::write(
        home.path().join(".agents/skills/demo/extra.txt"),
        "tampered",
    )
    .unwrap();
    let (code, doc) = run(
        home.path(),
        project.path(),
        &["doctor", "--global", "--json"],
    );
    assert_eq!(code, 2, "{doc}");
    assert_eq!(doc["result"]["healthy"], false);
    assert!(doc["result"]["issues"]
        .as_array()
        .unwrap()
        .iter()
        .any(|i| i["code"] == "MODIFIED"));
}
