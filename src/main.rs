use clap::{Args, Parser, Subcommand};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{self, IsTerminal, Write};
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use tempfile::TempDir;

type Result<T> = std::result::Result<T, CliError>;

#[derive(Debug)]
struct CliError {
    code: &'static str,
    message: String,
    exit: i32,
}
fn err<T>(code: &'static str, message: impl Into<String>) -> Result<T> {
    Err(CliError {
        code,
        message: message.into(),
        exit: 1,
    })
}

#[derive(Parser, Debug)]
#[command(name = "skillzentrale", version, about = "Manage local agent skills with shared canonical entities", long_about = None)]
struct Cli {
    #[arg(long, global = true, help = "Emit one JSON document on stdout")]
    json: bool,
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand, Debug)]
enum Commands {
    #[command(subcommand)]
    Agent(AgentCommand),
    #[command(subcommand)]
    Skill(SkillCommand),
    Sync(SyncArgs),
    Doctor(DoctorArgs),
}

#[derive(Subcommand, Debug)]
enum AgentCommand {
    Scan(ScanArgs),
    List(ScanArgs),
    Show(ShowAgentArgs),
    Redirect(RedirectArgs),
}

#[derive(Subcommand, Debug)]
enum SkillCommand {
    List(SkillListArgs),
    Show(SkillShowArgs),
    Add(AddArgs),
    Adopt(AdoptArgs),
    Remove(RemoveArgs),
    Update(UpdateArgs),
}

#[derive(Args, Debug, Clone, Default)]
struct ScopeArgs {
    #[arg(long, help = "User scope")]
    global: bool,
    #[arg(long, help = "Project scope")]
    project: bool,
}
impl ScopeArgs {
    fn one(&self) -> Result<Scope> {
        match (self.global, self.project) {
            (true, false) => Ok(Scope::Global),
            (false, true) => Ok(Scope::Project),
            (false, false) => err(
                "SCOPE_REQUIRED",
                "Specify exactly one of --global or --project",
            ),
            (true, true) => err(
                "SCOPE_CONFLICT",
                "--global and --project are mutually exclusive",
            ),
        }
    }
    fn optional(&self) -> Result<Option<Scope>> {
        match (self.global, self.project) {
            (true, false) => Ok(Some(Scope::Global)),
            (false, true) => Ok(Some(Scope::Project)),
            (false, false) => Ok(None),
            (true, true) => err(
                "SCOPE_CONFLICT",
                "--global and --project are mutually exclusive",
            ),
        }
    }
}

#[derive(Args, Debug, Clone)]
struct ConfirmArgs {
    #[arg(long, help = "Show the plan without changing files")]
    dry_run: bool,
    #[arg(long, help = "Approve and apply the plan without prompting")]
    yes: bool,
    #[arg(
        long,
        value_name = "SHA256",
        help = "Require the displayed plan hash to match"
    )]
    plan_hash: Option<String>,
}

#[derive(Args, Debug, Clone)]
struct ScanArgs {
    #[command(flatten)]
    scope: ScopeArgs,
}

#[derive(Args, Debug, Clone)]
struct ShowAgentArgs {
    agent: String,
    #[command(flatten)]
    scope: ScopeArgs,
}

#[derive(Args, Debug)]
struct RedirectArgs {
    agent: String,
    target: PathBuf,
    #[command(flatten)]
    scope: ScopeArgs,
    #[command(flatten)]
    confirm: ConfirmArgs,
}

#[derive(Args, Debug)]
struct SkillListArgs {
    #[arg(long)]
    agent: Option<String>,
    #[command(flatten)]
    scope: ScopeArgs,
}

#[derive(Args, Debug)]
struct SkillShowArgs {
    skill: String,
    #[command(flatten)]
    scope: ScopeArgs,
}

#[derive(Args, Debug)]
struct AddArgs {
    source: String,
    #[arg(long = "skill", required = true)]
    skills: Vec<String>,
    #[arg(long = "agent", required = true)]
    agents: Vec<String>,
    #[arg(long, help = "Subdirectory containing skills within the source")]
    subdir: Option<PathBuf>,
    #[arg(long = "ref", help = "Git branch or tag to clone")]
    git_ref: Option<String>,
    #[command(flatten)]
    scope: ScopeArgs,
    #[command(flatten)]
    confirm: ConfirmArgs,
}

#[derive(Args, Debug)]
struct AdoptArgs {
    skill: String,
    #[arg(long = "from-agent")]
    from_agent: String,
    #[command(flatten)]
    scope: ScopeArgs,
    #[command(flatten)]
    confirm: ConfirmArgs,
}

#[derive(Args, Debug)]
struct RemoveArgs {
    skills: Vec<String>,
    #[arg(long = "agent", required = true)]
    agents: Vec<String>,
    #[arg(
        long,
        help = "Also delete the canonical entity when no other managed links remain"
    )]
    purge: bool,
    #[command(flatten)]
    scope: ScopeArgs,
    #[command(flatten)]
    confirm: ConfirmArgs,
}

#[derive(Args, Debug)]
struct UpdateArgs {
    skills: Vec<String>,
    #[command(flatten)]
    scope: ScopeArgs,
    #[command(flatten)]
    confirm: ConfirmArgs,
}

#[derive(Args, Debug)]
struct SyncArgs {
    #[command(flatten)]
    scope: ScopeArgs,
    #[command(flatten)]
    confirm: ConfirmArgs,
}

#[derive(Args, Debug)]
struct DoctorArgs {
    #[command(flatten)]
    scope: ScopeArgs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
enum Scope {
    Global,
    Project,
}

struct Env {
    home: PathBuf,
    cwd: PathBuf,
}
impl Env {
    fn load() -> Result<Self> {
        let home = if let Ok(v) = std::env::var("SKILLZENTRALE_HOME") {
            PathBuf::from(v)
        } else if cfg!(windows) {
            std::env::var_os("USERPROFILE")
                .map(PathBuf::from)
                .ok_or_else(|| CliError {
                    code: "HOME_UNAVAILABLE",
                    message: "USERPROFILE is not set".into(),
                    exit: 1,
                })?
        } else {
            std::env::var_os("HOME")
                .map(PathBuf::from)
                .ok_or_else(|| CliError {
                    code: "HOME_UNAVAILABLE",
                    message: "HOME is not set".into(),
                    exit: 1,
                })?
        };
        let cwd = std::env::current_dir().map_err(ioerr("CWD_UNAVAILABLE"))?;
        Ok(Self {
            home: abs_path(&home),
            cwd: abs_path(&cwd),
        })
    }
    fn store(&self, scope: Scope) -> PathBuf {
        match scope {
            Scope::Global => self.home.join(".agents").join("skills"),
            Scope::Project => self.cwd.join(".agents").join("skills"),
        }
    }
    fn agent_root(&self, def: &AgentDef, scope: Scope) -> PathBuf {
        match scope {
            Scope::Global => self.home.join(def.global_root),
            Scope::Project => self.cwd.join(def.project_root),
        }
    }
    fn state_dir(&self) -> PathBuf {
        self.home.join(".skillzentrale")
    }
    fn lock_path(&self, scope: Scope) -> PathBuf {
        match scope {
            Scope::Global => self.state_dir().join("lock.json"),
            Scope::Project => self.cwd.join("skillzentrale-lock.json"),
        }
    }
}
fn abs_path(p: &Path) -> PathBuf {
    if p.is_absolute() {
        p.to_path_buf()
    } else {
        std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join(p)
    }
}
fn ioerr(code: &'static str) -> impl FnOnce(io::Error) -> CliError {
    move |e| CliError {
        code,
        message: e.to_string(),
        exit: 1,
    }
}

struct AgentDef {
    id: &'static str,
    display: &'static str,
    commands: &'static [&'static str],
    configs: &'static [&'static str],
    global_root: &'static str,
    project_root: &'static str,
}
const AGENTS: &[AgentDef] = &[
    AgentDef {
        id: "dsh",
        display: "DeepSeek Harness",
        commands: &["dsh"],
        configs: &[".dsh"],
        global_root: ".dsh/skills",
        project_root: ".agents/skills",
    },
    AgentDef {
        id: "claude-code",
        display: "Claude Code",
        commands: &["claude"],
        configs: &[".claude"],
        global_root: ".claude/skills",
        project_root: ".agents/skills",
    },
    AgentDef {
        id: "codex",
        display: "Codex",
        commands: &["codex"],
        configs: &[".codex"],
        global_root: ".codex/skills",
        project_root: ".agents/skills",
    },
    AgentDef {
        id: "cursor",
        display: "Cursor",
        commands: &["cursor", "cursor-agent"],
        configs: &[".cursor"],
        global_root: ".cursor/skills",
        project_root: ".agents/skills",
    },
    AgentDef {
        id: "gemini-cli",
        display: "Gemini CLI",
        commands: &["gemini"],
        configs: &[".gemini"],
        global_root: ".gemini/skills",
        project_root: ".agents/skills",
    },
    AgentDef {
        id: "github-copilot",
        display: "GitHub Copilot",
        commands: &["copilot"],
        configs: &[".copilot"],
        global_root: ".copilot/skills",
        project_root: ".agents/skills",
    },
    AgentDef {
        id: "opencode",
        display: "OpenCode",
        commands: &["opencode"],
        configs: &[".config/opencode"],
        global_root: ".config/opencode/skills",
        project_root: ".agents/skills",
    },
    AgentDef {
        id: "kimi-code",
        display: "Kimi Code",
        commands: &["kimi", "kimi-cli"],
        configs: &[".kimi", ".kimi-code"],
        global_root: ".kimi-code/skills",
        project_root: ".agents/skills",
    },
    AgentDef {
        id: "qoder",
        display: "Qoder",
        commands: &["qoder"],
        configs: &[".qoder"],
        global_root: ".qoder/skills",
        project_root: ".agents/skills",
    },
    AgentDef {
        id: "qoder-cn",
        display: "Qoder CN",
        commands: &["qoder-cn"],
        configs: &[".qoder-cn"],
        global_root: ".qoder-cn/skills",
        project_root: ".agents/skills",
    },
    AgentDef {
        id: "qwen-code",
        display: "Qwen Code",
        commands: &["qwen"],
        configs: &[".qwen"],
        global_root: ".qwen/skills",
        project_root: ".agents/skills",
    },
    AgentDef {
        id: "aider-desk",
        display: "Aider Desk",
        commands: &["aider", "aider-desk"],
        configs: &[".aider-desk"],
        global_root: ".aider-desk/skills",
        project_root: ".agents/skills",
    },
    AgentDef {
        id: "universal",
        display: "Universal Agents",
        commands: &[],
        configs: &[".agents"],
        global_root: ".agents/skills",
        project_root: ".agents/skills",
    },
];
fn find_agent(id: &str) -> Result<&'static AgentDef> {
    AGENTS.iter().find(|a| a.id == id).ok_or_else(|| CliError {
        code: "UNKNOWN_AGENT",
        message: format!("Unknown agent '{id}'"),
        exit: 1,
    })
}
fn which(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    let exts: Vec<String> = if cfg!(windows) {
        std::env::var("PATHEXT")
            .unwrap_or_else(|_| ".EXE;.CMD;.BAT;.COM".into())
            .split(';')
            .map(|s| s.to_ascii_lowercase())
            .collect()
    } else {
        vec![String::new()]
    };
    for dir in std::env::split_paths(&path) {
        let direct = dir.join(name);
        if direct.is_file() {
            return Some(direct);
        }
        if cfg!(windows) {
            for ext in &exts {
                let p = dir.join(format!("{name}{ext}"));
                if p.is_file() {
                    return Some(p);
                }
            }
        }
    }
    None
}
fn is_link_meta(meta: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        meta.file_type().is_symlink() || meta.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    {
        meta.file_type().is_symlink()
    }
}
fn link_kind(p: &Path) -> String {
    match fs::symlink_metadata(p) {
        Ok(m) if is_link_meta(&m) => "link".into(),
        Ok(m) if m.is_dir() => "directory".into(),
        Ok(_) => "file".into(),
        Err(_) => "missing".into(),
    }
}
fn root_info(p: &Path) -> Value {
    let meta = fs::symlink_metadata(p).ok();
    let exists = meta.is_some();
    let target = if meta.as_ref().map(is_link_meta).unwrap_or(false) {
        fs::read_link(p).ok().map(|x| x.display().to_string())
    } else {
        None
    };
    json!({"path": p.display().to_string(), "exists": exists, "link_kind": link_kind(p), "target": target, "readable": fs::read_dir(p).is_ok()})
}
fn agent_value(env: &Env, def: &AgentDef, scope: Scope) -> Value {
    let cmd = def.commands.iter().find_map(|c| which(c).map(|p| (c, p)));
    let config_exists = def.configs.iter().any(|c| env.home.join(c).exists());
    let root = env.agent_root(def, scope);
    json!({
        "id": def.id, "display_name": def.display,
        "command_found": cmd.as_ref().map(|(c, _)| *c), "command_path": cmd.as_ref().map(|(_, p)| p.display().to_string()),
        "config_exists": config_exists, "skills_root": root_info(&root),
        "detection_status": if cmd.is_some() && (config_exists || root.exists()) { "installed" } else if config_exists || root.exists() { "configuration_only" } else if cmd.is_some() { "command_only" } else { "not_detected" }
    })
}
fn readable_scope(scope: Option<Scope>) -> Vec<Scope> {
    scope
        .map(|s| vec![s])
        .unwrap_or_else(|| vec![Scope::Global, Scope::Project])
}

fn cmd_agents(env: &Env, sub: AgentCommand) -> Result<Output> {
    match sub {
        AgentCommand::Scan(a) | AgentCommand::List(a) => {
            let scope = a.scope.optional()?;
            let rows: Vec<Value> = readable_scope(scope)
                .iter()
                .flat_map(|s| AGENTS.iter().map(move |d| agent_value(env, d, *s)))
                .collect();
            Ok(Output::new(json!({"agents": rows})))
        }
        AgentCommand::Show(a) => {
            let def = find_agent(&a.agent)?;
            let scopes = readable_scope(a.scope.optional()?);
            let rows: Vec<Value> = scopes.iter().map(|s| agent_value(env, def, *s)).collect();
            Ok(Output::new(json!({"agent": def.id, "scopes": rows})))
        }
        AgentCommand::Redirect(a) => redirect(env, a),
    }
}

fn cmd_skills(env: &Env, sub: SkillCommand) -> Result<Output> {
    match sub {
        SkillCommand::List(a) => list_skills(env, a),
        SkillCommand::Show(a) => show_skill(env, a),
        SkillCommand::Add(a) => add_skills(env, a),
        SkillCommand::Adopt(a) => adopt_skill(env, a),
        SkillCommand::Remove(a) => remove_skills(env, a),
        SkillCommand::Update(a) => update_skills(env, a),
    }
}

fn read_skill_meta(dir: &Path) -> Result<(String, String)> {
    let path = dir.join("SKILL.md");
    let raw = fs::read_to_string(&path).map_err(|_| CliError {
        code: "INVALID_SKILL",
        message: format!("Missing or unreadable SKILL.md in {}", dir.display()),
        exit: 1,
    })?;
    let mut lines = raw.lines();
    if lines.next().map(str::trim) != Some("---") {
        return err(
            "INVALID_SKILL",
            format!("SKILL.md lacks YAML frontmatter: {}", path.display()),
        );
    }
    let mut name = None;
    let mut description = None;
    for line in lines {
        if line.trim() == "---" {
            break;
        }
        if let Some((k, v)) = line.split_once(':') {
            let v = v.trim().trim_matches('"').trim_matches('\'').to_string();
            if k.trim() == "name" {
                name = Some(v.clone());
            }
            if k.trim() == "description" {
                description = Some(v);
            }
        }
    }
    let name = name.ok_or_else(|| CliError {
        code: "INVALID_SKILL",
        message: format!("Missing name in {}", path.display()),
        exit: 1,
    })?;
    let description = description.ok_or_else(|| CliError {
        code: "INVALID_SKILL",
        message: format!("Missing description in {}", path.display()),
        exit: 1,
    })?;
    if description.trim().is_empty() {
        return err("INVALID_SKILL", "Skill description must not be empty");
    }
    safe_name(&name)?;
    let dir_name = dir.file_name().and_then(|x| x.to_str()).unwrap_or("");
    if dir_name != name {
        return err(
            "INVALID_SKILL",
            format!("Skill name '{name}' does not match directory '{dir_name}'"),
        );
    }
    Ok((name, description))
}
fn safe_name(name: &str) -> Result<()> {
    if name.is_empty()
        || name.len() > 80
        || name.starts_with('.')
        || !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return err(
            "INVALID_SKILL_NAME",
            format!("Invalid skill name '{name}': use ASCII letters, digits, '-' or '_'"),
        );
    }
    Ok(())
}
const MAX_SOURCE_FILES: usize = 10_000;
const MAX_SOURCE_BYTES: u64 = 64 * 1024 * 1024;
const MAX_SOURCE_FILE_BYTES: u64 = 16 * 1024 * 1024;

fn collect_files(
    root: &Path,
    current: &Path,
    out: &mut Vec<(String, Vec<u8>)>,
    total_bytes: &mut u64,
) -> Result<()> {
    let rd = fs::read_dir(current).map_err(|e| CliError {
        code: "SKILL_READ_FAILED",
        message: format!("{}: {e}", current.display()),
        exit: 1,
    })?;
    for entry in rd {
        let entry = entry.map_err(ioerr("SKILL_READ_FAILED"))?;
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if name == ".git" {
            continue;
        }
        let meta = fs::symlink_metadata(&path).map_err(|e| CliError {
            code: "SKILL_READ_FAILED",
            message: format!("{}: {e}", path.display()),
            exit: 1,
        })?;
        if is_link_meta(&meta) {
            return err(
                "UNSAFE_SOURCE",
                format!(
                    "Symbolic links are not allowed in skill sources: {}",
                    path.display()
                ),
            );
        }
        if meta.is_dir() {
            collect_files(root, &path, out, total_bytes)?;
        } else if meta.is_file() {
            if out.len() >= MAX_SOURCE_FILES {
                return err("SOURCE_FILES_LIMIT", "Skill source exceeds 10000 files");
            }
            let size = meta.len();
            if size > MAX_SOURCE_FILE_BYTES {
                return err(
                    "SOURCE_FILE_TOO_LARGE",
                    "A skill source file exceeds 16 MiB",
                );
            }
            *total_bytes = total_bytes.saturating_add(size);
            if *total_bytes > MAX_SOURCE_BYTES {
                return err("SOURCE_SIZE_LIMIT", "Skill source exceeds 64 MiB");
            }
            let rel = path.strip_prefix(root).map_err(|_| CliError {
                code: "UNSAFE_SOURCE",
                message: "Path escaped the skill directory".into(),
                exit: 1,
            })?;
            let rel = rel
                .components()
                .map(|c| c.as_os_str().to_string_lossy().to_string())
                .collect::<Vec<_>>()
                .join("/");
            out.push((
                rel,
                fs::read(&path).map_err(|e| CliError {
                    code: "SKILL_READ_FAILED",
                    message: format!("{}: {e}", path.display()),
                    exit: 1,
                })?,
            ));
        } else {
            return err(
                "UNSAFE_SOURCE",
                format!("Unsupported file type: {}", path.display()),
            );
        }
    }
    Ok(())
}
fn hash_dir(root: &Path) -> Result<String> {
    if fs::symlink_metadata(root)
        .map(|m| is_link_meta(&m))
        .unwrap_or(false)
    {
        return err(
            "UNSAFE_SOURCE",
            "A skill entity must be a regular directory",
        );
    }
    let mut files = Vec::new();
    let mut total_bytes = 0u64;
    collect_files(root, root, &mut files, &mut total_bytes)?;
    files.sort_by(|a, b| a.0.cmp(&b.0));
    let mut h = Sha256::new();
    for (rel, bytes) in files {
        h.update(rel.as_bytes());
        h.update([0]);
        h.update(&bytes);
        h.update([0]);
    }
    Ok(hex(&h.finalize()))
}
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
fn copy_tree(src: &Path, dst: &Path) -> Result<()> {
    fs::create_dir_all(dst).map_err(ioerr("COPY_FAILED"))?;
    for entry in fs::read_dir(src).map_err(ioerr("COPY_FAILED"))? {
        let entry = entry.map_err(ioerr("COPY_FAILED"))?;
        let name = entry.file_name();
        let sp = entry.path();
        let dp = dst.join(&name);
        let meta = fs::symlink_metadata(&sp).map_err(ioerr("COPY_FAILED"))?;
        if is_link_meta(&meta) {
            return err(
                "UNSAFE_SOURCE",
                format!("Refusing to copy symbolic link {}", sp.display()),
            );
        }
        if meta.is_dir() {
            copy_tree(&sp, &dp)?;
        } else {
            fs::copy(&sp, &dp).map_err(ioerr("COPY_FAILED"))?;
        }
    }
    Ok(())
}
fn remove_tree(p: &Path) -> Result<()> {
    if !p.exists() && !fs::symlink_metadata(p).is_ok() {
        return Ok(());
    }
    let meta = fs::symlink_metadata(p).map_err(ioerr("REMOVE_FAILED"))?;
    if is_link_meta(&meta) {
        remove_link(p)
    } else if meta.is_dir() {
        fs::remove_dir_all(p).map_err(ioerr("REMOVE_FAILED"))
    } else {
        fs::remove_file(p).map_err(ioerr("REMOVE_FAILED"))
    }
}

fn validate_subdir(p: &Path) -> Result<()> {
    for c in p.components() {
        if matches!(
            c,
            Component::ParentDir | Component::RootDir | Component::Prefix(_)
        ) {
            return err(
                "UNSAFE_SUBPATH",
                "Source subdirectory must stay within the repository",
            );
        }
    }
    Ok(())
}
struct Acquired {
    _temp: Option<TempDir>,
    repo: PathBuf,
    commit: Option<String>,
    original_source: String,
}
fn acquire(source: &str, git_ref: Option<&str>, exact_commit: Option<&str>) -> Result<Acquired> {
    let local = PathBuf::from(source);
    if local.exists() {
        if !local.is_dir() {
            return err(
                "LOCAL_PATH_NOT_DIRECTORY",
                format!("Source is not a directory: {source}"),
            );
        }
        let repo = fs::canonicalize(&local).map_err(ioerr("SOURCE_READ_FAILED"))?;
        let commit = if repo.join(".git").exists() {
            git(&repo, &["rev-parse", "HEAD"])?
                .trim()
                .to_string()
                .into()
        } else {
            None
        };
        return Ok(Acquired {
            _temp: None,
            repo,
            commit,
            original_source: abs_path(&local).display().to_string(),
        });
    }
    if let Some(local_file_url) = source.strip_prefix("file:///") {
        let local_repo = PathBuf::from(local_file_url);
        if !local_repo.is_dir() {
            return err(
                "LOCAL_PATH_NOT_FOUND",
                format!("File source does not exist: {source}"),
            );
        }
        let temp = tempfile::tempdir().map_err(ioerr("TEMP_UNAVAILABLE"))?;
        let repo = temp.path().join("repo");
        copy_tree(&local_repo, &repo)?;
        if let Some(revision) = exact_commit {
            git(&repo, &["checkout", "--quiet", "--detach", revision])?;
        } else if let Some(revision) = git_ref {
            git(&repo, &["checkout", "--quiet", revision])?;
        }
        let commit = Some(git(&repo, &["rev-parse", "HEAD"])?.trim().to_string());
        return Ok(Acquired {
            _temp: Some(temp),
            repo,
            commit,
            original_source: source.to_string(),
        });
    }
    let url = if let Some(local_file_url) = source.strip_prefix("file:///") {
        local_file_url.to_string()
    } else if source.starts_with("http://")
        || source.starts_with("https://")
        || source.starts_with("git@")
        || source.starts_with("ssh://")
    {
        source.to_string()
    } else if source.matches('/').count() == 1
        && !source.starts_with('.')
        && !Path::new(source).is_absolute()
    {
        format!("https://github.com/{source}.git")
    } else {
        return err(
            "LOCAL_PATH_NOT_FOUND",
            format!("Source does not exist: {source}"),
        );
    };
    let temp = tempfile::tempdir().map_err(ioerr("TEMP_UNAVAILABLE"))?;
    let repo = temp.path().join("repo");
    if let Some(commit) = exact_commit {
        let output = Command::new("git")
            .args([
                "clone",
                "--quiet",
                "--no-checkout",
                "--",
                &url,
                &repo.to_string_lossy(),
            ])
            .output()
            .map_err(|_| CliError {
                code: "GIT_UNAVAILABLE",
                message: "git is required for remote sources".into(),
                exit: 1,
            })?;
        if !output.status.success() {
            return err(
                "SOURCE_FETCH_FAILED",
                format!(
                    "git clone failed: {}",
                    String::from_utf8_lossy(&output.stderr)
                ),
            );
        }
        let fetch = Command::new("git")
            .current_dir(&repo)
            .args(["fetch", "--quiet", "--depth", "1", "origin", commit])
            .status()
            .map_err(|_| CliError {
                code: "GIT_UNAVAILABLE",
                message: "git is required".into(),
                exit: 1,
            })?;
        if !fetch.success() {
            return err(
                "SOURCE_FETCH_FAILED",
                format!("Cannot fetch pinned commit {commit}"),
            );
        }
        let checkout = Command::new("git")
            .current_dir(&repo)
            .args(["checkout", "--quiet", "--detach", "FETCH_HEAD"])
            .status()
            .map_err(ioerr("SOURCE_FETCH_FAILED"))?;
        if !checkout.success() {
            return err("SOURCE_FETCH_FAILED", "Cannot check out pinned commit");
        }
    } else {
        let mut cmd = Command::new("git");
        cmd.args(["clone", "--quiet", "--depth", "1", "--no-tags"]);
        if let Some(r) = git_ref {
            cmd.args(["--branch", r]);
        }
        cmd.args(["--", &url, &repo.to_string_lossy()]);
        let output = cmd.output().map_err(|_| CliError {
            code: "GIT_UNAVAILABLE",
            message: "git is required for remote sources".into(),
            exit: 1,
        })?;
        if !output.status.success() {
            return err(
                "SOURCE_FETCH_FAILED",
                format!(
                    "git clone failed: {}",
                    String::from_utf8_lossy(&output.stderr)
                ),
            );
        }
    }
    let commit = Some(git(&repo, &["rev-parse", "HEAD"])?.trim().to_string());
    Ok(Acquired {
        _temp: Some(temp),
        repo,
        commit,
        original_source: url,
    })
}
fn git(repo: &Path, args: &[&str]) -> Result<String> {
    let out = Command::new("git")
        .current_dir(repo)
        .args(args)
        .output()
        .map_err(|_| CliError {
            code: "GIT_UNAVAILABLE",
            message: "git is required".into(),
            exit: 1,
        })?;
    if !out.status.success() {
        return err(
            "SOURCE_FETCH_FAILED",
            String::from_utf8_lossy(&out.stderr).to_string(),
        );
    }
    Ok(String::from_utf8_lossy(&out.stdout).to_string())
}
fn discover(
    root: &Path,
    wanted: &[String],
    subdir: Option<&Path>,
    commit: Option<&str>,
    original_source: &str,
) -> Result<BTreeMap<String, FoundSkill>> {
    let base = if let Some(s) = subdir {
        validate_subdir(s)?;
        let p = root.join(s);
        if !p.is_dir() {
            return err(
                "SOURCE_SUBDIR_NOT_FOUND",
                format!("Subdirectory not found: {}", s.display()),
            );
        }
        p
    } else {
        root.to_path_buf()
    };
    let mut candidates = Vec::new();
    fn walk(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
        if depth > 5 {
            return;
        }
        if dir.join("SKILL.md").exists() {
            out.push(dir.to_path_buf());
            return;
        }
        let Ok(rd) = fs::read_dir(dir) else {
            return;
        };
        for e in rd.flatten() {
            let p = e.path();
            if p.file_name().map(|n| n == ".git").unwrap_or(false) {
                continue;
            }
            if let Ok(m) = fs::symlink_metadata(&p) {
                if m.is_dir() && !is_link_meta(&m) {
                    walk(&p, depth + 1, out);
                }
            }
        }
    }
    walk(&base, 0, &mut candidates);
    let mut found = BTreeMap::new();
    for dir in candidates {
        let (name, _) = read_skill_meta(&dir)?;
        if wanted.contains(&name) {
            if found.contains_key(&name) {
                return err(
                    "AMBIGUOUS_SKILL",
                    format!("Multiple skills named '{name}' in source"),
                );
            }
            let rel = dir
                .strip_prefix(root)
                .ok()
                .map(|p| p.display().to_string())
                .unwrap_or_default();
            found.insert(
                name.clone(),
                FoundSkill {
                    dir,
                    relative_dir: rel,
                    commit: commit.map(str::to_string),
                    source: original_source.to_string(),
                    sha256: String::new(),
                },
            );
        }
    }
    for w in wanted {
        if !found.contains_key(w) {
            return err(
                "SKILL_NOT_FOUND",
                format!("Requested skill '{w}' was not found in the source"),
            );
        }
    }
    Ok(found)
}
struct FoundSkill {
    dir: PathBuf,
    relative_dir: String,
    commit: Option<String>,
    source: String,
    sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct LockFile {
    version: u32,
    skills: BTreeMap<String, LockEntry>,
}
impl Default for LockFile {
    fn default() -> Self {
        Self {
            version: 1,
            skills: BTreeMap::new(),
        }
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
struct LockEntry {
    source: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    git_ref: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    commit: Option<String>,
    sha256: String,
    skill_path: Option<String>,
    agents: Vec<String>,
}
fn load_lock(env: &Env, scope: Scope) -> Result<LockFile> {
    let p = env.lock_path(scope);
    if !p.exists() {
        return Ok(LockFile::default());
    }
    let raw = fs::read_to_string(&p).map_err(ioerr("LOCK_READ_FAILED"))?;
    serde_json::from_str(&raw).map_err(|e| CliError {
        code: "INVALID_LOCK",
        message: format!("Cannot parse {}: {e}", p.display()),
        exit: 1,
    })
}
fn write_lock(env: &Env, scope: Scope, lock: &LockFile) -> Result<()> {
    let p = env.lock_path(scope);
    if let Some(parent) = p.parent() {
        fs::create_dir_all(parent).map_err(ioerr("STATE_WRITE_FAILED"))?;
    }
    let tmp = p.with_extension(format!("json.tmp-{}", std::process::id()));
    fs::write(&tmp, serde_json::to_vec_pretty(lock).unwrap())
        .map_err(ioerr("STATE_WRITE_FAILED"))?;
    // Rename replaces the old file without deleting it first, preserving the
    // previously committed lock when replacement fails.
    fs::rename(&tmp, &p).map_err(|error| {
        let _ = fs::remove_file(&tmp);
        CliError {
            code: "STATE_WRITE_FAILED",
            message: error.to_string(),
            exit: 1,
        }
    })
}

#[derive(Debug, Serialize, Clone)]
struct Action {
    kind: String,
    skill: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    agent: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    target: Option<String>,
    status: String,
}
fn action(
    kind: &str,
    skill: &str,
    agent: Option<&str>,
    path: Option<&Path>,
    target: Option<&Path>,
    status: &str,
) -> Action {
    Action {
        kind: kind.into(),
        skill: skill.into(),
        agent: agent.map(str::to_string),
        path: path.map(|p| p.display().to_string()),
        target: target.map(|p| p.display().to_string()),
        status: status.into(),
    }
}
#[derive(Debug, Serialize, Clone)]
struct Plan {
    hash: String,
    requires_confirmation: bool,
    scope: Scope,
    actions: Vec<Action>,
}
fn make_plan(scope: Scope, actions: Vec<Action>) -> Plan {
    let mut h = Sha256::new();
    h.update(b"skillzentrale-plan-v1\0");
    h.update(serde_json::to_vec(&actions).unwrap());
    Plan {
        hash: hex(&h.finalize()),
        requires_confirmation: true,
        scope,
        actions,
    }
}
struct Output {
    result: Value,
    plan: Option<Plan>,
    exit: i32,
}
impl Output {
    fn new(result: Value) -> Self {
        Self {
            result,
            plan: None,
            exit: 0,
        }
    }
    fn planned(plan: Plan) -> Self {
        Self {
            result: Value::Null,
            plan: Some(plan),
            exit: 0,
        }
    }
}
enum Gate {
    Dry(Plan),
    Applied,
}
fn approve(confirm: &ConfirmArgs, plan: Plan, command_name: &str) -> Result<Gate> {
    if let Some(expected) = &confirm.plan_hash {
        if expected != &plan.hash {
            return err(
                "PLAN_MISMATCH",
                format!(
                    "Plan hash mismatch: expected {expected}, current is {}",
                    plan.hash
                ),
            );
        }
    }
    if confirm.dry_run {
        return Ok(Gate::Dry(plan));
    }
    if confirm.yes {
        return Ok(Gate::Applied);
    }
    if io::stdin().is_terminal() {
        eprintln!(
            "Command: {command_name}\nScope: {:?}\nActions:\n{}",
            plan.scope,
            serde_json::to_string_pretty(&plan.actions).unwrap()
        );
        eprint!("Apply this plan? [y/N] ");
        io::stderr().flush().ok();
        let mut answer = String::new();
        io::stdin()
            .read_line(&mut answer)
            .map_err(ioerr("CONFIRM_READ_FAILED"))?;
        if answer.trim().eq_ignore_ascii_case("y") || answer.trim().eq_ignore_ascii_case("yes") {
            return Ok(Gate::Applied);
        }
        return err("CANCELLED", "Plan was not confirmed");
    }
    Err(CliError {
        code: "CONFIRMATION_REQUIRED",
        message: format!("A modifying command requires confirmation. Re-run with --dry-run to inspect, then --yes or --plan-hash {} to apply", plan.hash),
        exit: 1,
    })
}

fn create_link(target: &Path, link: &Path) -> Result<()> {
    if let Some(parent) = link.parent() {
        fs::create_dir_all(parent).map_err(ioerr("ROOT_CREATE_FAILED"))?;
    }
    #[cfg(windows)]
    {
        let first_err = match std::os::windows::fs::symlink_dir(target, link) {
            Ok(()) => return Ok(()),
            Err(e) => e,
        };
        let script = format!(
            "New-Item -ItemType Junction -Path '{}' -Target '{}' | Out-Null",
            ps_quote(&link.display().to_string()),
            ps_quote(&target.display().to_string())
        );
        let mut utf16 = Vec::new();
        for u in script.encode_utf16() {
            utf16.extend_from_slice(&u.to_le_bytes());
        }
        let encoded = base64(&utf16);
        let out = Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-EncodedCommand", &encoded])
            .output()
            .map_err(ioerr("LINK_CREATE_FAILED"))?;
        if out.status.success() {
            Ok(())
        } else {
            err(
                "LINK_CREATE_FAILED",
                format!(
                    "Could not create junction: {first_err:?}; {}",
                    String::from_utf8_lossy(&out.stderr)
                ),
            )
        }
    }
    #[cfg(not(windows))]
    {
        std::os::unix::fs::symlink(target, link).map_err(ioerr("LINK_CREATE_FAILED"))
    }
}
#[cfg(windows)]
fn ps_quote(s: &str) -> String {
    s.replace('\'', "''")
}
#[cfg(windows)]
fn base64(data: &[u8]) -> String {
    const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in data.chunks(3) {
        let n = ((chunk[0] as u32) << 16)
            | ((*chunk.get(1).unwrap_or(&0) as u32) << 8)
            | (*chunk.get(2).unwrap_or(&0) as u32);
        out.push(T[((n >> 18) & 63) as usize] as char);
        out.push(T[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 {
            T[((n >> 6) & 63) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            T[(n & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}
fn remove_link(link: &Path) -> Result<()> {
    #[cfg(windows)]
    {
        fs::remove_dir(link)
            .or_else(|_| fs::remove_file(link))
            .map_err(ioerr("UNLINK_FAILED"))
    }
    #[cfg(not(windows))]
    {
        fs::remove_file(link).map_err(ioerr("UNLINK_FAILED"))
    }
}
fn points_to(link: &Path, target: &Path) -> bool {
    if let (Ok(a), Ok(b)) = (fs::canonicalize(link), fs::canonicalize(target)) {
        return a == b;
    }
    let Ok(declared) = fs::read_link(link) else {
        return false;
    };
    let joined = if declared.is_absolute() {
        declared
    } else {
        link.parent().unwrap_or(Path::new(".")).join(declared)
    };
    let left = lexical_path(&joined);
    let right = lexical_path(target);
    let clean = |p: &Path| {
        p.to_string_lossy()
            .replace('/', "\\")
            .trim_start_matches(r"\\?\")
            .trim_start_matches(r"\??\")
            .to_string()
    };
    if cfg!(windows) {
        let (l, r) = (clean(&left), clean(&right));
        l.eq_ignore_ascii_case(&r)
            || l.to_ascii_lowercase().ends_with(&format!(
                "\\{}",
                r.to_ascii_lowercase().trim_start_matches("\\\\?\\")
            ))
    } else {
        left == right
    }
}
fn lexical_path(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

fn list_skills(env: &Env, a: SkillListArgs) -> Result<Output> {
    let scopes = readable_scope(a.scope.optional()?);
    let mut rows = Vec::new();
    for scope in scopes {
        let store = env.store(scope);
        let mut seen = BTreeSet::new();
        for def in AGENTS {
            if let Some(filter) = &a.agent {
                if filter != def.id {
                    continue;
                }
            }
            let root = env.agent_root(def, scope);
            let Ok(rd) = fs::read_dir(&root) else {
                continue;
            };
            for e in rd.flatten() {
                let p = e.path();
                let Some(name) = p.file_name().and_then(|s| s.to_str()).map(str::to_string) else {
                    continue;
                };
                let (Ok(meta), Ok(real)) = (fs::metadata(&p), fs::canonicalize(&p)) else {
                    continue;
                };
                if !meta.is_dir() {
                    continue;
                }
                let canonical = fs::canonicalize(store.join(&name)).ok();
                let kind = if is_link_meta(&fs::symlink_metadata(&p).unwrap()) {
                    if canonical.as_ref() == Some(&real) {
                        "managed_link"
                    } else {
                        "unmanaged_link"
                    }
                } else if canonical.as_ref() == Some(&real) {
                    "canonical"
                } else {
                    "directory"
                };
                let key = format!(
                    "{}::{name}::{}",
                    match scope {
                        Scope::Global => "global",
                        Scope::Project => "project",
                    },
                    kind
                );
                if !seen.insert(key) {
                    continue;
                }
                let valid = read_skill_meta(&p).is_ok();
                let hash = if valid { hash_dir(&p).ok() } else { None };
                rows.push(json!({"name": name, "description": read_skill_meta(&p).map(|x| x.1).unwrap_or_default(), "scope": scope, "agent": def.id, "path": p.display().to_string(), "kind": kind, "valid": valid, "sha256": hash}));
            }
        }
    }
    rows.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
    Ok(Output::new(json!({"skills": rows})))
}
fn show_skill(env: &Env, a: SkillShowArgs) -> Result<Output> {
    safe_name(&a.skill)?;
    let list = list_skills(
        env,
        SkillListArgs {
            agent: None,
            scope: a.scope,
        },
    )?;
    let matches: Vec<Value> = list.result["skills"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|v| v["name"] == a.skill)
        .cloned()
        .collect();
    if matches.is_empty() {
        return err(
            "SKILL_NOT_FOUND",
            format!("Skill '{}' is not present in readable roots", a.skill),
        );
    }
    Ok(Output::new(json!({"skill": a.skill, "locations": matches})))
}

fn add_skills(env: &Env, a: AddArgs) -> Result<Output> {
    let scope = a.scope.one()?;
    let mut agents = Vec::new();
    for id in &a.agents {
        find_agent(id)?;
        agents.push(id.clone());
    }
    agents.sort();
    agents.dedup();
    let mut wanted = a.skills.clone();
    wanted.sort();
    wanted.dedup();
    for n in &wanted {
        safe_name(n)?;
    }
    let acquired = acquire(&a.source, a.git_ref.as_deref(), None)?;
    let mut found = discover(
        &acquired.repo,
        &wanted,
        a.subdir.as_deref(),
        acquired.commit.as_deref(),
        &acquired.original_source,
    )?;
    for s in found.values_mut() {
        s.sha256 = hash_dir(&s.dir)?;
    }
    let store = env.store(scope);
    let mut actions = Vec::new();
    for name in &wanted {
        let found_skill = &found[name];
        let canonical = store.join(name);
        let create = match fs::symlink_metadata(&canonical) {
            Err(_) => {
                actions.push(action(
                    "create_entity",
                    name,
                    None,
                    Some(&canonical),
                    Some(&found_skill.dir),
                    "create",
                ));
                true
            }
            Ok(m) => {
                if is_link_meta(&m) || !m.is_dir() {
                    return err(
                        "CONFLICT",
                        format!(
                            "Canonical path is not a managed directory: {}",
                            canonical.display()
                        ),
                    );
                }
                let existing = hash_dir(&canonical)?;
                if existing != found_skill.sha256 {
                    return err(
                        "CONFLICT",
                        format!("Skill '{}' already exists with different content", name),
                    );
                }
                false
            }
        };
        let _ = create;
        for id in &agents {
            let def = find_agent(id)?;
            let agent_root = env.agent_root(def, scope);
            if fs::canonicalize(&agent_root).ok() == fs::canonicalize(&store).ok()
                && agent_root.exists()
            {
                continue;
            }
            if agent_root == store {
                continue;
            }
            let link = agent_root.join(name);
            match fs::symlink_metadata(&link) {
                Err(_) => actions.push(action(
                    "link",
                    name,
                    Some(id),
                    Some(&link),
                    Some(&canonical),
                    "create",
                )),
                Ok(m) if is_link_meta(&m) && points_to(&link, &canonical) => {}
                Ok(_) => {
                    return err(
                        "CONFLICT",
                        format!("Unmanaged target already exists: {}", link.display()),
                    )
                }
            }
        }
    }
    let plan = make_plan(scope, actions);
    match approve(&a.confirm, plan.clone(), "skill add")? {
        Gate::Dry(p) => return Ok(Output::planned(p)),
        Gate::Applied => {}
    }
    let mut created_entity = Vec::new();
    let mut created_links = Vec::new();
    let outcome = (|| -> Result<()> {
        for name in &wanted {
            let canonical = store.join(name);
            if !canonical.exists() {
                fs::create_dir_all(&store).map_err(ioerr("STORE_CREATE_FAILED"))?;
                let staging = store.join(format!(".{name}.staging-{}", std::process::id()));
                remove_tree(&staging)?;
                copy_tree(&found[name].dir, &staging)?;
                fs::rename(&staging, &canonical).map_err(ioerr("INSTALL_FAILED"))?;
                created_entity.push(canonical.clone());
            }
        }
        for act in &plan.actions {
            if act.kind == "link" {
                let link = PathBuf::from(act.path.as_ref().unwrap());
                let target = PathBuf::from(act.target.as_ref().unwrap());
                create_link(&target, &link)?;
                created_links.push(link);
            }
        }
        let mut lock = load_lock(env, scope)?;
        for name in &wanted {
            let s = &found[name];
            let mut who = lock
                .skills
                .get(name)
                .map(|e| e.agents.clone())
                .unwrap_or_default();
            who.extend(agents.clone());
            who.sort();
            who.dedup();
            lock.skills.insert(
                name.clone(),
                LockEntry {
                    source: s.source.clone(),
                    git_ref: a.git_ref.clone(),
                    commit: s.commit.clone(),
                    sha256: s.sha256.clone(),
                    skill_path: Some(s.relative_dir.clone()),
                    agents: who,
                },
            );
        }
        write_lock(env, scope, &lock)
    })();
    if let Err(e) = outcome {
        for l in created_links.iter().rev() {
            let _ = remove_link(l);
        }
        for p in created_entity.iter().rev() {
            let _ = remove_tree(p);
        }
        return Err(CliError {
            code: e.code,
            message: format!("{}; rollback attempted for new paths", e.message),
            exit: e.exit,
        });
    }
    Ok(Output::new(
        json!({"applied": true, "plan_hash": plan.hash, "skills": wanted, "agents": agents, "scope": scope, "actions": plan.actions}),
    ))
}

fn adopt_skill(env: &Env, a: AdoptArgs) -> Result<Output> {
    let scope = a.scope.one()?;
    safe_name(&a.skill)?;
    let def = find_agent(&a.from_agent)?;
    let store = env.store(scope);
    let canonical = store.join(&a.skill);
    let origin = env.agent_root(def, scope).join(&a.skill);
    let meta = fs::symlink_metadata(&origin).map_err(|_| CliError {
        code: "SKILL_NOT_FOUND",
        message: format!(
            "Skill '{}' was not found for agent '{}'",
            a.skill, a.from_agent
        ),
        exit: 1,
    })?;
    if is_link_meta(&meta) {
        if points_to(&origin, &canonical) {
            return Ok(Output::new(
                json!({"adopted": false, "already_managed": true, "skill": a.skill}),
            ));
        }
        return err(
            "UNMANAGED_LINK",
            format!(
                "Selected location is a link to an unrelated target: {}",
                origin.display()
            ),
        );
    }
    if !meta.is_dir() {
        return err("INVALID_SKILL", "Adoption source is not a directory");
    }
    read_skill_meta(&origin)?;
    let source_hash = hash_dir(&origin)?;
    let existing_hash = match fs::symlink_metadata(&canonical) {
        Err(_) => None,
        Ok(m) if !is_link_meta(&m) && m.is_dir() => Some(hash_dir(&canonical)?),
        Ok(_) => {
            return err(
                "CONFLICT",
                "Canonical target is not a regular skill directory",
            )
        }
    };
    if let Some(h) = &existing_hash {
        if h != &source_hash {
            return err(
                "CONFLICT",
                format!("Canonical skill '{}' has different content", a.skill),
            );
        }
    }
    let mut actions = Vec::new();
    if existing_hash.is_none() {
        actions.push(action(
            "adopt_entity",
            &a.skill,
            None,
            Some(&canonical),
            Some(&origin),
            "move_or_copy",
        ));
    }
    if fs::canonicalize(&origin).ok() != fs::canonicalize(&canonical).ok() {
        actions.push(action(
            "link",
            &a.skill,
            Some(def.id),
            Some(&origin),
            Some(&canonical),
            "create",
        ));
    }
    let plan = make_plan(scope, actions);
    match approve(&a.confirm, plan.clone(), "skill adopt")? {
        Gate::Dry(p) => return Ok(Output::planned(p)),
        Gate::Applied => {}
    }
    if existing_hash.is_some() {
        let backup =
            origin
                .parent()
                .unwrap()
                .join(format!(".{}.adopted-{}", a.skill, std::process::id()));
        fs::rename(&origin, &backup).map_err(ioerr("ADOPT_FAILED"))?;
        if let Err(e) = create_link(&canonical, &origin) {
            let _ = fs::rename(&backup, &origin);
            return Err(e);
        }
        remove_tree(&backup)?;
    } else {
        fs::create_dir_all(&store).map_err(ioerr("STORE_CREATE_FAILED"))?;
        if fs::rename(&origin, &canonical).is_err() {
            let staging = store.join(format!(".{}.adopt-{}", a.skill, std::process::id()));
            if let Err(e) = copy_tree(&origin, &staging).and_then(|_| {
                let copied = hash_dir(&staging)?;
                if copied != source_hash {
                    return err("COPY_VERIFY_FAILED", "Copied skill hash mismatch");
                }
                Ok(())
            }) {
                let _ = remove_tree(&staging);
                return Err(e);
            }
            fs::rename(&staging, &canonical).map_err(ioerr("ADOPT_FAILED"))?;
            let backup = origin.parent().unwrap().join(format!(
                ".{}.adopt-source-{}",
                a.skill,
                std::process::id()
            ));
            fs::rename(&origin, &backup).map_err(ioerr("ADOPT_FAILED"))?;
            if let Err(e) = create_link(&canonical, &origin) {
                let _ = fs::rename(&backup, &origin);
                let _ = remove_tree(&canonical);
                return Err(e);
            }
            remove_tree(&backup)?;
        } else if let Err(e) = create_link(&canonical, &origin) {
            let _ = fs::rename(&canonical, &origin);
            return Err(e);
        }
    }
    Ok(Output::new(
        json!({"adopted": true, "skill": a.skill, "sha256": source_hash, "scope": scope, "actions": plan.actions}),
    ))
}

fn managed_links(env: &Env, scope: Scope, skill: &str) -> Result<Vec<(String, PathBuf)>> {
    let store = env.store(scope);
    let mut out = Vec::new();
    for def in AGENTS {
        let root = env.agent_root(def, scope);
        if root == store {
            continue;
        }
        let p = root.join(skill);
        if fs::symlink_metadata(&p)
            .map(|m| is_link_meta(&m))
            .unwrap_or(false)
            && points_to(&p, &store.join(skill))
        {
            out.push((def.id.to_string(), p));
        }
    }
    Ok(out)
}
fn remove_skills(env: &Env, a: RemoveArgs) -> Result<Output> {
    let scope = a.scope.one()?;
    let mut agents = Vec::new();
    for id in &a.agents {
        find_agent(id)?;
        agents.push(id.clone());
    }
    agents.sort();
    agents.dedup();
    let mut names = a.skills.clone();
    names.sort();
    names.dedup();
    if names.is_empty() {
        return err("SKILL_REQUIRED", "Provide at least one skill name");
    }
    for n in &names {
        safe_name(n)?;
    }
    let store = env.store(scope);
    let mut actions = Vec::new();
    let mut to_unlink = Vec::new();
    let mut lock = load_lock(env, scope)?;
    for name in &names {
        let canonical = store.join(name);
        for id in &agents {
            let p = env.agent_root(find_agent(id)?, scope).join(name);
            match fs::symlink_metadata(&p) {
                Err(_) => {}
                Ok(m) if is_link_meta(&m) && points_to(&p, &canonical) => {
                    actions.push(action(
                        "unlink",
                        name,
                        Some(id),
                        Some(&p),
                        Some(&canonical),
                        "remove_link",
                    ));
                    to_unlink.push(p);
                }
                Ok(m) if is_link_meta(&m) => {
                    return err(
                        "UNMANAGED_LINK",
                        format!("Refusing to remove unmanaged link: {}", p.display()),
                    )
                }
                Ok(_) => {
                    return err(
                        "UNMANAGED_SKILL",
                        format!("Refusing to remove unmanaged directory: {}", p.display()),
                    )
                }
            }
        }
        if a.purge && fs::symlink_metadata(&canonical).is_ok() {
            if is_link_meta(&fs::symlink_metadata(&canonical).unwrap()) {
                return err(
                    "UNSAFE_ENTITY",
                    "Canonical skill path is a link, refusing purge",
                );
            }
            for (id, p) in managed_links(env, scope, name)? {
                if !to_unlink.contains(&p) {
                    actions.push(action(
                        "unlink_other_reader",
                        name,
                        Some(&id),
                        Some(&p),
                        Some(&canonical),
                        "remove_link_for_purge",
                    ));
                    to_unlink.push(p);
                }
            }
            actions.push(action(
                "delete_entity",
                name,
                None,
                Some(&canonical),
                None,
                "purge",
            ));
        }
    }
    if actions.is_empty() {
        return err(
            "SKILL_NOT_FOUND",
            "No selected managed link or entity exists for removal",
        );
    }
    let plan = make_plan(scope, actions);
    match approve(&a.confirm, plan.clone(), "skill remove")? {
        Gate::Dry(p) => return Ok(Output::planned(p)),
        Gate::Applied => {}
    }
    let mut failures = Vec::new();
    let mut remaining = Vec::new();
    for p in &to_unlink {
        if let Err(e) = remove_link(p) {
            failures.push(format!("{}: {}", p.display(), e.message));
            remaining.push(p.clone());
        }
    }
    if a.purge {
        for name in &names {
            let canonical = store.join(name);
            if fs::symlink_metadata(&canonical).is_ok() {
                if remaining.iter().any(|p| {
                    p.parent().and_then(|x| x.file_name())
                        == Some(std::ffi::OsStr::new(name.as_str()))
                }) {
                    failures.push(format!("Purge kept {name}: an unlink failed"));
                } else if let Err(e) = remove_tree(&canonical) {
                    failures.push(format!("{}: {}", canonical.display(), e.message));
                } else {
                    lock.skills.remove(name);
                }
            } else {
                lock.skills.remove(name);
            }
        }
    }
    if !a.purge {
        for name in &names {
            if let Some(entry) = lock.skills.get_mut(name) {
                entry.agents.retain(|x| !agents.contains(x));
            }
        }
    }
    if let Err(e) = write_lock(env, scope, &lock) {
        failures.push(format!("lock: {}", e.message));
    }
    if !failures.is_empty() {
        return err("PARTIAL_FAILURE", failures.join("; "));
    }
    Ok(Output::new(
        json!({"applied": true, "plan_hash": plan.hash, "removed": names, "purged": a.purge}),
    ))
}

struct FetchedSkill {
    skill: FoundSkill,
    _temp: Option<TempDir>,
}
fn fetch_entry(
    _env: &Env,
    _scope: Scope,
    name: &str,
    entry: &LockEntry,
    use_pinned: bool,
) -> Result<FetchedSkill> {
    let commit = if use_pinned {
        entry.commit.as_deref()
    } else {
        None
    };
    if use_pinned && commit.is_none() {
        return err(
            "LOCK_HAS_NO_COMMIT",
            format!("Lock entry '{name}' has no pinned commit"),
        );
    }
    let acq = acquire(&entry.source, entry.git_ref.as_deref(), commit)?;
    let sub = entry
        .skill_path
        .as_ref()
        .map(Path::new)
        .and_then(|p| p.parent())
        .filter(|p| !p.as_os_str().is_empty());
    let mut map = discover(
        &acq.repo,
        &[name.to_string()],
        sub,
        acq.commit.as_deref(),
        &entry.source,
    )?;
    let skill = map.remove(name).ok_or_else(|| CliError {
        code: "SKILL_NOT_FOUND",
        message: format!("Locked skill '{name}' missing from source"),
        exit: 1,
    })?;
    Ok(FetchedSkill {
        skill,
        _temp: acq._temp,
    })
}
fn replace_entity(canonical: &Path, source: &Path) -> Result<()> {
    let store = canonical.parent().unwrap();
    fs::create_dir_all(store).map_err(ioerr("STORE_CREATE_FAILED"))?;
    let stage = store.join(format!(
        ".{}.update-{}",
        canonical.file_name().unwrap().to_string_lossy(),
        std::process::id()
    ));
    let backup = store.join(format!(
        ".{}.backup-{}",
        canonical.file_name().unwrap().to_string_lossy(),
        std::process::id()
    ));
    let _ = remove_tree(&stage);
    let _ = remove_tree(&backup);
    copy_tree(source, &stage)?;
    fs::rename(canonical, &backup).map_err(ioerr("UPDATE_FAILED"))?;
    if let Err(e) = fs::rename(&stage, canonical) {
        let _ = fs::rename(&backup, canonical);
        let _ = remove_tree(&stage);
        return Err(CliError {
            code: "UPDATE_FAILED",
            message: e.to_string(),
            exit: 1,
        });
    }
    remove_tree(&backup)
}
fn update_skills(env: &Env, a: UpdateArgs) -> Result<Output> {
    let scope = a.scope.one()?;
    let mut lock = load_lock(env, scope)?;
    let mut names = if a.skills.is_empty() {
        lock.skills.keys().cloned().collect::<Vec<_>>()
    } else {
        a.skills.clone()
    };
    names.sort();
    names.dedup();
    if names.is_empty() {
        return err(
            "NO_LOCKED_SKILLS",
            "No locked skills are available to update",
        );
    }
    let store = env.store(scope);
    let mut actions = Vec::new();
    let mut fetched = Vec::new();
    let mut old_hashes = BTreeMap::new();
    for name in &names {
        safe_name(name)?;
        let entry = lock
            .skills
            .get(name)
            .ok_or_else(|| CliError {
                code: "SKILL_NOT_LOCKED",
                message: format!("Skill '{name}' is not in the lock file"),
                exit: 1,
            })?
            .clone();
        let canonical = store.join(name);
        if fs::symlink_metadata(&canonical).is_err() {
            return err(
                "MISSING_ENTITY",
                format!("Canonical entity missing: {}", canonical.display()),
            );
        }
        let old_hash = hash_dir(&canonical)?;
        if old_hash != entry.sha256 {
            return err(
                "MODIFIED",
                format!("Skill '{name}' was modified locally; refusing to overwrite"),
            );
        }
        let found = fetch_entry(env, scope, name, &entry, false)?;
        let new_hash = hash_dir(&found.skill.dir)?;
        let affected: Vec<String> = managed_links(env, scope, name)?
            .into_iter()
            .map(|x| x.0)
            .collect();
        actions.push(action(
            "update_entity",
            name,
            None,
            Some(&canonical),
            Some(&found.skill.dir),
            "replace",
        ));
        actions.push(action(
            "notify_readers",
            name,
            None,
            Some(&canonical),
            None,
            &format!("affected_agents={}", affected.join(",")),
        ));
        old_hashes.insert(name.clone(), old_hash);
        fetched.push((name.clone(), entry, found, new_hash));
    }
    let plan = make_plan(scope, actions);
    if let Some(expected) = &a.confirm.plan_hash {
        if expected != &plan.hash {
            return err("PLAN_MISMATCH", "Plan hash mismatch");
        }
    }
    match approve(&a.confirm, plan.clone(), "skill update")? {
        Gate::Dry(p) => return Ok(Output::planned(p)),
        Gate::Applied => {}
    }
    let mut updated = Vec::new();
    for (name, entry, found, new_hash) in fetched {
        let canonical = store.join(&name);
        if let Err(e) = replace_entity(&canonical, &found.skill.dir) {
            return err(
                "PARTIAL_FAILURE",
                format!(
                    "Updated {:?}; failed on {}: {} (previous versions remain linked)",
                    updated, name, e.message
                ),
            );
        }
        if let Some(e) = lock.skills.get_mut(&name) {
            e.sha256 = new_hash.clone();
            e.commit = found.skill.commit.clone();
        }
        updated.push(json!({"name": name, "previous_sha256": old_hashes[&name], "sha256": new_hash, "commit": found.skill.commit, "source": entry.source}));
    }
    write_lock(env, scope, &lock)?;
    Ok(Output::new(
        json!({"applied": true, "plan_hash": plan.hash, "updated": updated}),
    ))
}

fn sync(env: &Env, a: SyncArgs) -> Result<Output> {
    let scope = a.scope.one()?;
    let lock = load_lock(env, scope)?;
    let store = env.store(scope);
    let mut actions = Vec::new();
    let mut prepared = Vec::new();
    for (name, entry) in &lock.skills {
        safe_name(name)?;
        let found = fetch_entry(env, scope, name, entry, true)?;
        let hash = hash_dir(&found.skill.dir)?;
        if hash != entry.sha256 {
            return err(
                "LOCK_HASH_MISMATCH",
                format!("Fetched content for '{name}' does not match locked sha256"),
            );
        }
        let canonical = store.join(name);
        match fs::symlink_metadata(&canonical) {
            Err(_) => actions.push(action(
                "sync_entity",
                name,
                None,
                Some(&canonical),
                Some(&found.skill.dir),
                "create",
            )),
            Ok(m) if is_link_meta(&m) || !m.is_dir() => {
                return err(
                    "CONFLICT",
                    format!("Canonical path is not a directory: {}", canonical.display()),
                )
            }
            Ok(_) => {
                if hash_dir(&canonical)? != entry.sha256 {
                    return err(
                        "MODIFIED",
                        format!(
                            "Installed skill '{name}' differs from lock; refusing to overwrite"
                        ),
                    );
                }
            }
        }
        for id in &entry.agents {
            let def = find_agent(id)?;
            let root = env.agent_root(def, scope);
            if root == store {
                continue;
            }
            let link = root.join(name);
            match fs::symlink_metadata(&link) {
                Err(_) => actions.push(action(
                    "sync_link",
                    name,
                    Some(id),
                    Some(&link),
                    Some(&canonical),
                    "create",
                )),
                Ok(m) if is_link_meta(&m) && points_to(&link, &canonical) => {}
                Ok(_) => {
                    return err(
                        "CONFLICT",
                        format!("Unmanaged target blocks sync: {}", link.display()),
                    )
                }
            }
        }
        prepared.push((name.clone(), found));
    }
    let plan = make_plan(scope, actions);
    match approve(&a.confirm, plan.clone(), "sync")? {
        Gate::Dry(p) => return Ok(Output::planned(p)),
        Gate::Applied => {}
    }
    for (name, found) in prepared {
        let canonical = store.join(&name);
        if !canonical.exists() {
            fs::create_dir_all(&store).map_err(ioerr("STORE_CREATE_FAILED"))?;
            let stage = store.join(format!(".{name}.sync-{}", std::process::id()));
            let _ = remove_tree(&stage);
            copy_tree(&found.skill.dir, &stage)?;
            fs::rename(&stage, &canonical).map_err(ioerr("SYNC_FAILED"))?;
        }
    }
    let mut created = Vec::new();
    for act in &plan.actions {
        if act.kind == "sync_link" {
            let link = PathBuf::from(act.path.as_ref().unwrap());
            create_link(Path::new(act.target.as_ref().unwrap()), &link)?;
            created.push(link);
        }
    }
    Ok(Output::new(
        json!({"applied": true, "plan_hash": plan.hash, "restored": lock.skills.keys().collect::<Vec<_>>(), "actions": plan.actions, "created_links": created.len()}),
    ))
}

fn redirect(env: &Env, a: RedirectArgs) -> Result<Output> {
    let scope = a.scope.one()?;
    let def = find_agent(&a.agent)?;
    let old = env.agent_root(def, scope);
    let target = abs_path(&a.target);
    if old == target {
        return err(
            "REDIRECT_NOOP",
            "Target already equals the current skills root",
        );
    }
    if let Ok(m) = fs::symlink_metadata(&old) {
        if is_link_meta(&m) {
            return err(
                "ALREADY_REDIRECTED",
                "The agent skills root is already a link; refusing nested redirect",
            );
        }
    }
    if target.exists() {
        if !target.is_dir() {
            return err("TARGET_NOT_DIRECTORY", "Redirect target is not a directory");
        }
        if fs::read_dir(&target)
            .map(|mut x| x.next().is_some())
            .unwrap_or(true)
        {
            return err(
                "TARGET_NOT_EMPTY",
                "Redirect target must be absent or empty",
            );
        }
    }
    if scope == Scope::Project && old == env.store(scope) && old.exists() {
        return err(
            "REDIRECT_CANONICAL_FORBIDDEN",
            "Refusing to redirect the canonical store itself",
        );
    }
    let existed = old.exists();
    let mut actions = Vec::new();
    if existed {
        actions.push(action(
            "backup_root",
            "",
            Some(def.id),
            Some(&old),
            None,
            "copy",
        ));
        actions.push(action(
            "move_root",
            "",
            Some(def.id),
            Some(&old),
            Some(&target),
            "move",
        ));
    }
    actions.push(action(
        "redirect_root",
        "",
        Some(def.id),
        Some(&old),
        Some(&target),
        "create_link",
    ));
    let plan = make_plan(scope, actions);
    match approve(&a.confirm, plan.clone(), "agent redirect")? {
        Gate::Dry(p) => return Ok(Output::planned(p)),
        Gate::Applied => {}
    }
    let backup = env.state_dir().join("backups").join(format!(
        "{}-{}-{}",
        def.id,
        match scope {
            Scope::Global => "global",
            Scope::Project => "project",
        },
        std::process::id()
    ));
    if existed {
        copy_tree(&old, &backup)?;
    }
    if existed && old.is_dir() && !is_link_meta(&fs::symlink_metadata(&old).unwrap()) {
        if fs::rename(&old, &target).is_err() {
            fs::create_dir_all(&target).map_err(ioerr("REDIRECT_FAILED"))?;
            remove_tree(&old)?;
            copy_tree(&backup, &target)?;
        }
    } else {
        fs::create_dir_all(&target).map_err(ioerr("REDIRECT_FAILED"))?;
    }
    if let Err(e) = create_link(&target, &old) {
        let _ = remove_tree(&target);
        if existed {
            let _ = copy_tree(&backup, &old);
        }
        return err(
            "REDIRECT_FAILED",
            format!("{}; backup retained at {}", e.message, backup.display()),
        );
    }
    Ok(Output::new(
        json!({"applied": true, "plan_hash": plan.hash, "agent": def.id, "scope": scope, "target": target, "root": old, "backup": if existed { Some(backup.display().to_string()) } else { None }}),
    ))
}

fn doctor(env: &Env, a: DoctorArgs) -> Result<Output> {
    let scope = a.scope.optional()?;
    let mut issues = Vec::new();
    let mut scanned = Vec::new();
    for s in readable_scope(scope) {
        scanned.push(s);
        let store = env.store(s);
        if let Ok(rd) = fs::read_dir(&store) {
            for e in rd.flatten() {
                let p = e.path();
                let Some(name) = p.file_name().and_then(|x| x.to_str()).map(str::to_string) else {
                    continue;
                };
                if is_link_meta(
                    &fs::symlink_metadata(&p).unwrap_or_else(|_| fs::metadata(&p).unwrap()),
                ) {
                    issues.push(json!({"code":"UNSAFE_ENTITY","message":format!("Canonical entity is a link: {}", p.display()),"path":p.display().to_string()}));
                    continue;
                }
                if let Err(e) = read_skill_meta(&p) {
                    issues.push(json!({"code":e.code,"message":e.message,"path":p.display().to_string(),"skill":name}));
                }
            }
        }
        for def in AGENTS {
            let root = env.agent_root(def, s);
            let Ok(rd) = fs::read_dir(&root) else {
                continue;
            };
            for e in rd.flatten() {
                let p = e.path();
                let Ok(m) = fs::symlink_metadata(&p) else {
                    continue;
                };
                let Some(name) = p.file_name().and_then(|x| x.to_str()).map(str::to_string) else {
                    continue;
                };
                if is_link_meta(&m) {
                    if !p.exists() {
                        issues.push(json!({"code":"BROKEN_LINK","message":"Broken skill link","path":p.display().to_string(),"skill":name,"agent":def.id,"scope":s}));
                    } else if !points_to(&p, &store.join(&name)) {
                        issues.push(json!({"code":"UNMANAGED_LINK","message":"Link does not point to the canonical store","path":p.display().to_string(),"skill":name,"agent":def.id,"scope":s}));
                    }
                } else if m.is_dir()
                    && store.join(&name).exists()
                    && fs::canonicalize(&p).ok() != fs::canonicalize(store.join(&name)).ok()
                {
                    issues.push(json!({"code":"DUPLICATE_UNMANAGED","message":"Unmanaged directory duplicates a canonical skill","path":p.display().to_string(),"skill":name,"agent":def.id,"scope":s}));
                }
            }
        }
        if let Ok(lock) = load_lock(env, s) {
            for (name, entry) in &lock.skills {
                let canonical = store.join(name);
                if fs::symlink_metadata(&canonical).is_err() {
                    issues.push(json!({"code":"MISSING_ENTITY","message":"Locked skill is missing from the canonical store","path":canonical.display().to_string(),"skill":name,"scope":s}));
                    continue;
                }
                if let Ok(h) = hash_dir(&canonical) {
                    if h != entry.sha256 {
                        issues.push(json!({"code":"MODIFIED","message":"Canonical content differs from the lock hash","path":canonical.display().to_string(),"skill":name,"scope":s}));
                    }
                }
            }
        }
    }
    let exit = if issues.is_empty() { 0 } else { 2 };
    let mut out = Output::new(
        json!({"healthy": issues.is_empty(), "issue_count": issues.len(), "issues": issues, "scopes": scanned}),
    );
    out.exit = exit;
    Ok(out)
}

fn dispatch(cli: &Cli) -> Result<Output> {
    let env = Env::load()?;
    match &cli.command {
        Commands::Agent(c) => cmd_agents(
            &env,
            match c {
                AgentCommand::Scan(a) => AgentCommand::Scan(a.clone()),
                AgentCommand::List(a) => AgentCommand::List(a.clone()),
                AgentCommand::Show(a) => AgentCommand::Show(ShowAgentArgs {
                    agent: a.agent.clone(),
                    scope: a.scope.clone(),
                }),
                AgentCommand::Redirect(a) => AgentCommand::Redirect(RedirectArgs {
                    agent: a.agent.clone(),
                    target: a.target.clone(),
                    scope: a.scope.clone(),
                    confirm: a.confirm.clone(),
                }),
            },
        ),
        Commands::Skill(c) => cmd_skills(
            &env,
            match c {
                SkillCommand::List(a) => SkillCommand::List(SkillListArgs {
                    agent: a.agent.clone(),
                    scope: a.scope.clone(),
                }),
                SkillCommand::Show(a) => SkillCommand::Show(SkillShowArgs {
                    skill: a.skill.clone(),
                    scope: a.scope.clone(),
                }),
                SkillCommand::Add(a) => SkillCommand::Add(AddArgs {
                    source: a.source.clone(),
                    skills: a.skills.clone(),
                    agents: a.agents.clone(),
                    subdir: a.subdir.clone(),
                    git_ref: a.git_ref.clone(),
                    scope: a.scope.clone(),
                    confirm: a.confirm.clone(),
                }),
                SkillCommand::Adopt(a) => SkillCommand::Adopt(AdoptArgs {
                    skill: a.skill.clone(),
                    from_agent: a.from_agent.clone(),
                    scope: a.scope.clone(),
                    confirm: a.confirm.clone(),
                }),
                SkillCommand::Remove(a) => SkillCommand::Remove(RemoveArgs {
                    skills: a.skills.clone(),
                    agents: a.agents.clone(),
                    purge: a.purge,
                    scope: a.scope.clone(),
                    confirm: a.confirm.clone(),
                }),
                SkillCommand::Update(a) => SkillCommand::Update(UpdateArgs {
                    skills: a.skills.clone(),
                    scope: a.scope.clone(),
                    confirm: a.confirm.clone(),
                }),
            },
        ),
        Commands::Sync(a) => sync(
            &env,
            SyncArgs {
                scope: a.scope.clone(),
                confirm: a.confirm.clone(),
            },
        ),
        Commands::Doctor(a) => doctor(
            &env,
            DoctorArgs {
                scope: a.scope.clone(),
            },
        ),
    }
}
fn command_name(c: &Commands) -> String {
    match c {
        Commands::Agent(a) => format!(
            "agent {}",
            match a {
                AgentCommand::Scan(_) => "scan",
                AgentCommand::List(_) => "list",
                AgentCommand::Show(_) => "show",
                AgentCommand::Redirect(_) => "redirect",
            }
        ),
        Commands::Skill(s) => format!(
            "skill {}",
            match s {
                SkillCommand::List(_) => "list",
                SkillCommand::Show(_) => "show",
                SkillCommand::Add(_) => "add",
                SkillCommand::Adopt(_) => "adopt",
                SkillCommand::Remove(_) => "remove",
                SkillCommand::Update(_) => "update",
            }
        ),
        Commands::Sync(_) => "sync".into(),
        Commands::Doctor(_) => "doctor".into(),
    }
}
fn main() {
    let cli = Cli::parse();
    let command = command_name(&cli.command);
    let result = dispatch(&cli);
    let (response, code) = match result {
        Ok(out) => {
            let mut v = json!({"schema_version":1,"ok":true,"command":command,"result":out.result});
            if let Some(p) = out.plan {
                v["plan"] = serde_json::to_value(p).unwrap();
            }
            (v, out.exit)
        }
        Err(e) => (
            json!({"schema_version":1,"ok":false,"command":command,"error":{"code":e.code,"message":e.message}}),
            e.exit,
        ),
    };
    if cli.json {
        println!("{}", serde_json::to_string(&response).unwrap());
    } else {
        println!("{}", serde_json::to_string_pretty(&response).unwrap());
    }
    std::process::exit(code);
}
