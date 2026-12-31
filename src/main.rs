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
    List(ListArgs),
    Show(ShowAgentArgs),
    Redirect(RedirectArgs),
    Add(AgentAddArgs),
    Remove(AgentRemoveArgs),
}

#[derive(Args, Debug)]
struct AgentAddArgs {
    id: String,
    #[arg(long)]
    name: String,
    #[arg(long)]
    global_root: Option<String>,
    #[arg(long)]
    project_root: Option<String>,
    #[arg(long = "command")]
    commands: Vec<String>,
    #[arg(long = "config")]
    configs: Vec<String>,
}

#[derive(Args, Debug)]
struct AgentRemoveArgs {
    id: String,
}

#[derive(Subcommand, Debug)]
enum SkillCommand {
    List(SkillListArgs),
    Show(SkillShowArgs),
    Add(AddArgs),
    Adopt(AdoptArgs),
    Remove(RemoveArgs),
    Update(UpdateArgs),
    Clean(CleanArgs),
}

#[derive(Args, Debug, Clone, Default)]
struct ScopeArgs {
    #[arg(short = 'g', long, help = "User scope")]
    global: bool,
    #[arg(short = 'p', long, help = "Project scope")]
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
    #[arg(
        short = 'y',
        long,
        help = "Approve and apply the plan without prompting"
    )]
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
    #[arg(
        long,
        help = "Include every detected discovery state, not only installed Agents"
    )]
    all: bool,
}
#[derive(Args, Debug, Clone)]
struct ListArgs {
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
    #[arg(long, help = "Check Git-backed skills for changed upstream content")]
    updatable: bool,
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
    #[arg(help = "Local directory or Git URL")]
    source: String,
    #[arg(
        short = 's',
        long = "skill",
        num_args = 1..,
        action = clap::ArgAction::Append,
        help = "Select skill names; repeat or provide multiple values"
    )]
    skills: Vec<String>,
    #[arg(
        short = 'a',
        long = "agent",
        num_args = 1..,
        action = clap::ArgAction::Append,
        help = "Target Agent IDs; repeat or provide multiple values"
    )]
    agents: Vec<String>,
    #[arg(long, help = "Install every skill discovered in the source")]
    all: bool,
    #[arg(
        long = "skip-existing",
        help = "Skip a skill when its name exists in the store or any target Agent root"
    )]
    skip_existing: bool,
    #[arg(
        long = "exclude",
        num_args = 1..,
        action = clap::ArgAction::Append,
        help = "Exclude skill names or * and ? patterns; repeat or separate values with commas"
    )]
    excludes: Vec<String>,
    #[arg(
        short = 'l',
        long,
        help = "List available skills from the source without installing"
    )]
    list: bool,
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
    skill: Option<String>,
    #[arg(long = "from-agent")]
    from_agent: String,
    #[arg(long, help = "Adopt every skill in the selected Agent's skills root")]
    all: bool,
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
struct CleanArgs {
    #[arg(long = "agent", help = "Limit cleanup to one Agent")]
    agent: Option<String>,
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
impl Scope {
    fn as_str(self) -> &'static str {
        match self {
            Scope::Global => "global",
            Scope::Project => "project",
        }
    }
}

struct Env {
    home: PathBuf,
    cwd: PathBuf,
}
impl Env {
    fn load() -> Result<Self> {
        let home = user_home()?;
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
    fn agent_root(&self, def: &AgentDef, scope: Scope) -> Option<PathBuf> {
        let root = match scope {
            Scope::Global => def.global_root.as_deref()?,
            Scope::Project => def.project_root.as_deref()?,
        };
        let p = Path::new(root);
        Some(if p.is_absolute() {
            p.to_path_buf()
        } else {
            match scope {
                Scope::Global => self.home.join(p),
                Scope::Project => self.cwd.join(p),
            }
        })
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
fn user_home() -> Result<PathBuf> {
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
    Ok(abs_path(&home))
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct CustomAgent {
    id: String,
    name: String,
    #[serde(default)]
    commands: Vec<String>,
    #[serde(default)]
    configs: Vec<String>,
    #[serde(default)]
    global_root: Option<String>,
    #[serde(default)]
    project_root: Option<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
struct UserConfig {
    version: u32,
    #[serde(default)]
    agents: Vec<CustomAgent>,
}
fn config_path() -> Result<PathBuf> {
    Ok(user_home()?.join(".skillzentrale").join("config.json"))
}
fn load_config() -> Result<UserConfig> {
    let p = config_path()?;
    if !p.exists() {
        return Ok(UserConfig {
            version: 1,
            agents: Vec::new(),
        });
    }
    let raw = fs::read_to_string(&p).map_err(ioerr("CONFIG_READ_FAILED"))?;
    let cfg: UserConfig = serde_json::from_str(&raw).map_err(|e| CliError {
        code: "INVALID_CONFIG",
        message: format!("Cannot parse {}: {e}", p.display()),
        exit: 1,
    })?;
    if cfg.version != 1 {
        return err(
            "UNSUPPORTED_CONFIG_VERSION",
            "config.json version must be 1",
        );
    }
    Ok(cfg)
}
fn save_config(cfg: &UserConfig) -> Result<()> {
    let p = config_path()?;
    if let Some(parent) = p.parent() {
        fs::create_dir_all(parent).map_err(ioerr("CONFIG_WRITE_FAILED"))?;
    }
    let tmp = p.with_extension(format!("json.tmp-{}", std::process::id()));
    fs::write(&tmp, serde_json::to_vec_pretty(cfg).unwrap())
        .map_err(ioerr("CONFIG_WRITE_FAILED"))?;
    fs::rename(&tmp, &p).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        CliError {
            code: "CONFIG_WRITE_FAILED",
            message: e.to_string(),
            exit: 1,
        }
    })
}
fn all_agents() -> Vec<AgentDef> {
    let mut out = builtin_agents();
    if let Ok(cfg) = load_config() {
        out.extend(cfg.agents.into_iter().map(|a| AgentDef {
            id: a.id,
            display: a.name,
            commands: a.commands,
            configs: a.configs,
            global_root: a.global_root,
            project_root: a.project_root,
            aliases: Vec::new(),
        }));
    }
    out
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
fn required_agent_root(env: &Env, def: &AgentDef, scope: Scope) -> Result<PathBuf> {
    env.agent_root(def, scope).ok_or_else(|| CliError {
        code: "AGENT_SCOPE_UNSUPPORTED",
        message: format!("Agent '{}' has no {} skills root", def.id, scope.as_str()),
        exit: 1,
    })
}
fn ioerr(code: &'static str) -> impl FnOnce(io::Error) -> CliError {
    move |e| CliError {
        code,
        message: e.to_string(),
        exit: 1,
    }
}

#[derive(Debug, Clone)]
struct AgentDef {
    id: String,
    display: String,
    commands: Vec<String>,
    configs: Vec<String>,
    global_root: Option<String>,
    project_root: Option<String>,
    aliases: Vec<String>,
}

const SUPPORTED_AGENTS: &str = include_str!("agents_catalog.tsv");

fn builtin_agents() -> Vec<AgentDef> {
    let mut out = vec![AgentDef {
        id: "dsh".into(),
        display: "DeepSeek Harness".into(),
        commands: vec!["dsh".into()],
        configs: vec![".dsh".into()],
        global_root: Some(".dsh/skills".into()),
        project_root: Some(".agents/skills".into()),
        aliases: vec![],
    }];
    for line in SUPPORTED_AGENTS.lines() {
        let cols: Vec<&str> = line.split('|').collect();
        if cols.len() != 6 {
            continue;
        }
        let opt = |s: &str| {
            if s == "-" || s.is_empty() {
                None
            } else {
                Some(s.trim_end_matches('/').to_string())
            }
        };
        let list = |s: &str| {
            if s == "-" || s.is_empty() {
                Vec::new()
            } else {
                s.split(',')
                    .map(|x| x.trim().to_string())
                    .filter(|x| !x.is_empty())
                    .collect()
            }
        };
        out.push(AgentDef {
            id: cols[0].to_string(),
            display: cols[1].to_string(),
            commands: list(cols[2]),
            configs: list(cols[3]),
            global_root: opt(cols[4]),
            project_root: opt(cols[5]),
            aliases: vec![],
        });
    }
    if let Some(d) = out.iter_mut().find(|d| d.id == "kimi-code-cli") {
        d.aliases.push("kimi-code".into());
    }
    out
}

fn find_agent(id: &str) -> Result<AgentDef> {
    let all = all_agents();
    all.into_iter()
        .find(|a| a.id == id || a.aliases.iter().any(|x| x == id))
        .ok_or_else(|| CliError {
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
fn root_info_opt(root: Option<&Path>) -> Value {
    match root {
        Some(p) => root_info(p),
        None => {
            json!({"path": null, "exists": false, "link_kind": "not_applicable", "target": null, "readable": false})
        }
    }
}
fn skill_count(root: &Path) -> usize {
    fs::read_dir(root)
        .map(|rd| rd.flatten().filter(|e| e.path().is_dir()).count())
        .unwrap_or(0)
}
fn project_root_has_content(env: &Env, def: &AgentDef) -> bool {
    env.agent_root(def, Scope::Project)
        .and_then(|root| fs::read_dir(root).ok())
        .map(|mut entries| entries.next().is_some())
        .unwrap_or(false)
}
fn agent_value(env: &Env, def: &AgentDef, scope: Scope) -> Value {
    let cmd = def.commands.iter().find_map(|c| which(c).map(|p| (c, p)));
    let config_exists = def.configs.iter().any(|c| env.home.join(c).exists());
    let root = env.agent_root(def, scope);
    let has_root = root.as_ref().map(|p| p.exists()).unwrap_or(false);
    let count = root.as_ref().map(|p| skill_count(p)).unwrap_or(0);
    json!({
        "id": def.id, "display_name": def.display, "scope": scope,
        "command_found": cmd.as_ref().map(|(c, _)| *c), "command_path": cmd.as_ref().map(|(_, p)| p.display().to_string()),
        "config_exists": config_exists, "skills_root": root_info_opt(root.as_deref()), "skills_count": count,
        "detection_status": if root.is_none() { "not_applicable" } else if cmd.is_some() && (config_exists || has_root) { "installed" } else if config_exists || has_root { "configuration_only" } else if cmd.is_some() { "command_only" } else { "not_detected" }
    })
}
fn agent_catalog_value(env: &Env, def: &AgentDef) -> Value {
    let scope = if def.global_root.is_some() {
        Scope::Global
    } else {
        Scope::Project
    };
    let mut v = agent_value(env, def, scope);
    v["global_root"] = if def.global_root.is_some() {
        json!(env
            .agent_root(def, Scope::Global)
            .unwrap()
            .display()
            .to_string())
    } else {
        Value::Null
    };
    v["project_root"] = if def.project_root.is_some() {
        json!(env
            .agent_root(def, Scope::Project)
            .unwrap()
            .display()
            .to_string())
    } else {
        Value::Null
    };
    v["aliases"] = json!(def.aliases);
    v
}
fn readable_scope(scope: Option<Scope>) -> Vec<Scope> {
    scope
        .map(|s| vec![s])
        .unwrap_or_else(|| vec![Scope::Global, Scope::Project])
}

fn cmd_agents(env: &Env, sub: AgentCommand) -> Result<Output> {
    match sub {
        AgentCommand::List(a) => {
            let scope = a.scope.optional()?;
            let mut rows: Vec<Value> = all_agents()
                .iter()
                .map(|d| agent_catalog_value(env, d))
                .collect();
            if let Some(s) = scope {
                rows.retain(|v| v["scope"] == json!(s));
                for row in &mut rows {
                    if let Some(def) = all_agents()
                        .iter()
                        .find(|d| d.id == row["id"].as_str().unwrap_or(""))
                    {
                        *row = agent_value(env, def, s);
                        row["display_name"] = json!(def.display);
                    }
                }
            }
            Ok(Output::new(json!({"agents": rows})))
        }
        AgentCommand::Scan(a) => {
            let scope = a.scope.optional()?;
            let mut rows = Vec::new();
            let mut seen = BTreeSet::new();
            for def in all_agents() {
                for s in readable_scope(scope) {
                    if s == Scope::Project && !project_root_has_content(env, &def) {
                        continue;
                    }
                    let v = agent_value(env, &def, s);
                    let status = v["detection_status"].as_str();
                    if !a.all && status != Some("installed") {
                        continue;
                    }
                    if a.all
                        && !matches!(
                            status,
                            Some("installed" | "configuration_only" | "command_only")
                        )
                    {
                        continue;
                    }
                    let key = format!("{}|{}|{}", def.id, s.as_str(), v["skills_root"]["path"]);
                    if seen.insert(key) {
                        rows.push(v);
                    }
                }
            }
            Ok(Output::new(json!({"agents": rows})))
        }
        AgentCommand::Show(a) => {
            let def = find_agent(&a.agent)?;
            let scopes = readable_scope(a.scope.optional()?);
            let rows: Vec<Value> = scopes
                .iter()
                .filter(|s| **s != Scope::Project || project_root_has_content(env, &def))
                .map(|s| agent_value(env, &def, *s))
                .collect();
            Ok(Output::new(
                json!({"agent": def.id, "display_name": def.display, "scopes": rows}),
            ))
        }
        AgentCommand::Redirect(a) => redirect(env, a),
        AgentCommand::Add(a) => agent_add(a),
        AgentCommand::Remove(a) => agent_remove(a),
    }
}

fn safe_agent_id(id: &str) -> Result<()> {
    if id.is_empty()
        || id.len() > 80
        || id.starts_with('.')
        || id.starts_with('-')
        || !id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
    {
        return err(
            "INVALID_AGENT_ID",
            "Agent ID must use lowercase ASCII letters, digits, '-' or '_'",
        );
    }
    Ok(())
}
fn safe_relative(root: &str) -> Result<()> {
    let p = Path::new(root);
    if p.is_absolute()
        || p.components().any(|c| {
            matches!(
                c,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        })
        || root.contains('\0')
    {
        return err(
            "INVALID_AGENT_PATH",
            "Project root and config paths must be relative without '..'",
        );
    }
    Ok(())
}
fn agent_add(a: AgentAddArgs) -> Result<Output> {
    safe_agent_id(&a.id)?;
    if find_agent(&a.id).is_ok() {
        return err(
            "AGENT_ALREADY_EXISTS",
            format!("Agent '{}' is already supported or configured", a.id),
        );
    }
    if a.name.trim().is_empty() {
        return err("INVALID_AGENT_NAME", "Agent name must not be empty");
    }
    if a.global_root.is_none() && a.project_root.is_none() {
        return err(
            "AGENT_ROOT_REQUIRED",
            "Provide --global-root and/or --project-root",
        );
    }
    if let Some(p) = &a.global_root {
        if p.trim().is_empty() || p.contains('\0') {
            return err("INVALID_AGENT_PATH", "Global root must not be empty");
        }
    }
    if let Some(p) = &a.project_root {
        safe_relative(p)?;
    }
    for c in &a.configs {
        safe_relative(c)?;
    }
    for c in &a.commands {
        if c.trim().is_empty() || c.starts_with('-') || c.contains('\0') {
            return err(
                "INVALID_AGENT_COMMAND",
                "Command must be a non-option program name",
            );
        }
    }
    let mut cfg = load_config()?;
    cfg.agents.push(CustomAgent {
        id: a.id.clone(),
        name: a.name.clone(),
        commands: a.commands.clone(),
        configs: a.configs.clone(),
        global_root: a.global_root.clone(),
        project_root: a.project_root.clone(),
    });
    save_config(&cfg)?;
    Ok(Output::new(
        json!({"added": true, "agent": a.id, "name": a.name, "commands": a.commands, "configs": a.configs, "global_root": a.global_root, "project_root": a.project_root}),
    ))
}
fn agent_remove(a: AgentRemoveArgs) -> Result<Output> {
    let mut cfg = load_config()?;
    let Some(pos) = cfg.agents.iter().position(|x| x.id == a.id) else {
        return err(
            "CUSTOM_AGENT_NOT_FOUND",
            format!("Custom agent '{}' is not configured", a.id),
        );
    };
    let env = Env::load()?;
    for scope in [Scope::Global, Scope::Project] {
        let Some(root) = env.agent_root(
            &AgentDef {
                id: a.id.clone(),
                display: String::new(),
                commands: vec![],
                configs: vec![],
                global_root: cfg.agents[pos].global_root.clone(),
                project_root: cfg.agents[pos].project_root.clone(),
                aliases: vec![],
            },
            scope,
        ) else {
            continue;
        };
        let store = env.store(scope);
        if let Ok(rd) = fs::read_dir(&root) {
            for e in rd.flatten() {
                if let Ok(m) = fs::symlink_metadata(e.path()) {
                    if is_link_meta(&m) && points_to(&e.path(), &store.join(e.file_name())) {
                        return err(
                            "AGENT_HAS_MANAGED_LINKS",
                            "Remove managed links for this Agent before removing its definition",
                        );
                    }
                }
            }
        }
    }
    cfg.agents.remove(pos);
    save_config(&cfg)?;
    Ok(Output::new(json!({"removed": true, "agent": a.id})))
}

fn cmd_skills(env: &Env, sub: SkillCommand) -> Result<Output> {
    match sub {
        SkillCommand::List(a) => list_skills(env, a),
        SkillCommand::Show(a) => show_skill(env, a),
        SkillCommand::Add(a) => add_skills(env, a),
        SkillCommand::Adopt(a) => adopt_skill(env, a),
        SkillCommand::Remove(a) => remove_skills(env, a),
        SkillCommand::Update(a) => update_skills(env, a),
        SkillCommand::Clean(a) => clean_skills(env, a),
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
    let frontmatter_name = name.ok_or_else(|| CliError {
        code: "INVALID_SKILL",
        message: format!("Missing name in {}", path.display()),
        exit: 1,
    })?;
    if frontmatter_name.trim().is_empty() {
        return err("INVALID_SKILL", "Skill name in SKILL.md must not be empty");
    }
    let description = description.ok_or_else(|| CliError {
        code: "INVALID_SKILL",
        message: format!("Missing description in {}", path.display()),
        exit: 1,
    })?;
    if description.trim().is_empty() {
        return err("INVALID_SKILL", "Skill description must not be empty");
    }
    let dir_name = dir
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| CliError {
            code: "INVALID_SKILL",
            message: format!("Skill directory has no valid name: {}", dir.display()),
            exit: 1,
        })?;
    safe_name(dir_name)?;
    Ok((dir_name.to_string(), description))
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
fn skill_candidates(root: &Path, subdir: Option<&Path>) -> Result<Vec<PathBuf>> {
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
    Ok(candidates)
}
fn discover_matching(
    root: &Path,
    wanted: Option<&[String]>,
    subdir: Option<&Path>,
    commit: Option<&str>,
    original_source: &str,
) -> Result<BTreeMap<String, FoundSkill>> {
    let candidates = skill_candidates(root, subdir)?;
    let mut found = BTreeMap::new();
    for dir in candidates {
        let (name, _) = read_skill_meta(&dir)?;
        if wanted.map(|names| !names.contains(&name)).unwrap_or(false) {
            continue;
        }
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
    if let Some(wanted) = wanted {
        for name in wanted {
            if !found.contains_key(name) {
                return err(
                    "SKILL_NOT_FOUND",
                    format!("Requested skill '{name}' was not found in the source"),
                );
            }
        }
    }
    Ok(found)
}
fn discover(
    root: &Path,
    wanted: &[String],
    subdir: Option<&Path>,
    commit: Option<&str>,
    original_source: &str,
) -> Result<BTreeMap<String, FoundSkill>> {
    discover_matching(root, Some(wanted), subdir, commit, original_source)
}
fn discover_all(
    root: &Path,
    subdir: Option<&Path>,
    commit: Option<&str>,
    original_source: &str,
) -> Result<BTreeMap<String, FoundSkill>> {
    discover_matching(root, None, subdir, commit, original_source)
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
    let mut lock: LockFile = serde_json::from_str(&raw).map_err(|e| CliError {
        code: "INVALID_LOCK",
        message: format!("Cannot parse {}: {e}", p.display()),
        exit: 1,
    })?;
    for entry in lock.skills.values_mut() {
        if let Some(path) = &mut entry.skill_path {
            *path = path.replace('\\', "/");
        }
    }
    Ok(lock)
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
    #[serde(skip_serializing_if = "Option::is_none")]
    old_sha256: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    new_sha256: Option<String>,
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
        old_sha256: None,
        new_sha256: None,
    }
}
#[derive(Debug, Serialize, Clone)]
struct Plan {
    hash: String,
    requires_confirmation: bool,
    scope: Scope,
    actions: Vec<Action>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    skipped: Vec<Action>,
}
fn make_plan(scope: Scope, actions: Vec<Action>) -> Plan {
    make_plan_parts(scope, actions, Vec::new())
}
fn make_plan_parts(scope: Scope, actions: Vec<Action>, skipped: Vec<Action>) -> Plan {
    let mut h = Sha256::new();
    h.update(b"skillzentrale-plan-v1\0");
    h.update(serde_json::to_vec(&actions).unwrap());
    if !skipped.is_empty() {
        h.update(b"\0skipped\0");
        h.update(serde_json::to_vec(&skipped).unwrap());
    }
    Plan {
        hash: hex(&h.finalize()),
        requires_confirmation: !actions.is_empty(),
        scope,
        actions,
        skipped,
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
    fn planned_with(plan: Plan, result: Value) -> Self {
        Self {
            result,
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
    if plan.actions.is_empty() {
        return Ok(Gate::Applied);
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
    let declared = normalize_declared_target(&declared);
    let joined = if declared.is_absolute() {
        declared
    } else {
        link.parent().unwrap_or(Path::new(".")).join(declared)
    };
    let left = lexical_path(&joined);
    let right = lexical_path(target);
    if cfg!(windows) {
        let comparable = |p: &Path| {
            p.to_string_lossy()
                .replace('/', "\\")
                .trim_start_matches(r"\\?\")
                .trim_start_matches(r"\??\")
                .to_ascii_lowercase()
        };
        let (l, r) = (comparable(&left), comparable(&right));
        if l == r || l.ends_with(&format!("\\{r}")) {
            return true;
        }
        if let (Some(l), Some(r)) = (
            canonical_parent_candidate(&left),
            canonical_parent_candidate(&right),
        ) {
            return comparable(&l) == comparable(&r);
        }
        false
    } else {
        left == right
    }
}
fn normalize_declared_target(path: &Path) -> PathBuf {
    #[cfg(windows)]
    {
        let text = path.to_string_lossy();
        let stripped = if let Some(rest) = text.strip_prefix(r"\\?\Global\") {
            rest.to_string()
        } else if let Some(rest) = text.strip_prefix(r"\\?\") {
            if let Some(unc) = rest.strip_prefix("UNC\\") {
                format!(r"\\{unc}")
            } else {
                rest.to_string()
            }
        } else if let Some(rest) = text.strip_prefix(r"\??\") {
            rest.to_string()
        } else {
            text.to_string()
        };
        PathBuf::from(stripped)
    }
    #[cfg(not(windows))]
    {
        path.to_path_buf()
    }
}
fn canonical_parent_candidate(path: &Path) -> Option<PathBuf> {
    let normalized = normalize_declared_target(path);
    let parent = normalized.parent()?;
    let name = normalized.file_name()?;
    fs::canonicalize(parent)
        .ok()
        .map(|parent| parent.join(name))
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
    if let Some(filter) = &a.agent {
        find_agent(filter)?;
    }
    if a.updatable {
        return list_updatable(env, &a);
    }
    let scopes = readable_scope(a.scope.optional()?);
    let mut rows = Vec::new();
    for scope in scopes {
        let store = env.store(scope);
        let mut seen = BTreeSet::new();
        for def in all_agents() {
            if let Some(filter) = &a.agent {
                let wanted = find_agent(filter)?;
                if wanted.id != def.id {
                    continue;
                }
            }
            let Some(root) = env.agent_root(&def, scope) else {
                continue;
            };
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
                    "{}::{name}::{}::{}",
                    match scope {
                        Scope::Global => "global",
                        Scope::Project => "project",
                    },
                    def.id,
                    p.display()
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
fn list_updatable(env: &Env, a: &SkillListArgs) -> Result<Output> {
    let scopes = readable_scope(a.scope.optional()?);
    let mut rows = Vec::new();
    let mut checked = 0usize;
    for scope in scopes {
        let lock = load_lock(env, scope)?;
        let store = env.store(scope);
        for (name, entry) in &lock.skills {
            if let Some(filter) = &a.agent {
                let wanted = find_agent(filter)?;
                if !entry
                    .agents
                    .iter()
                    .any(|id| find_agent(id).map(|d| d.id == wanted.id).unwrap_or(false))
                {
                    continue;
                }
            }
            if entry.commit.is_none() {
                continue;
            }
            let canonical = store.join(name);
            let local = match fs::symlink_metadata(&canonical) {
                Ok(m) if m.is_dir() && !is_link_meta(&m) => hash_dir(&canonical)?,
                _ => continue,
            };
            if local != entry.sha256 {
                continue;
            }
            checked += 1;
            let fetched = fetch_entry(env, scope, name, entry, false).map_err(|e| CliError {
                code: "UPDATE_CHECK_FAILED",
                message: format!(
                    "Could not check updates for '{name}' from {}: {}",
                    entry.source, e.message
                ),
                exit: 1,
            })?;
            let latest = hash_dir(&fetched.skill.dir)?;
            if latest != entry.sha256 {
                rows.push(json!({
                    "name": name, "scope": scope, "repository": entry.source,
                    "current_commit": entry.commit, "latest_commit": fetched.skill.commit,
                    "current_sha256": entry.sha256, "latest_sha256": latest
                }));
            }
        }
    }
    rows.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
    Ok(Output::new(json!({"skills": rows, "checked": checked})))
}
fn show_skill(env: &Env, a: SkillShowArgs) -> Result<Output> {
    safe_name(&a.skill)?;
    let list = list_skills(
        env,
        SkillListArgs {
            agent: None,
            scope: a.scope,
            updatable: false,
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

fn parse_exclude_patterns(raw: &[String]) -> Result<Vec<String>> {
    let mut patterns = Vec::new();
    for value in raw {
        for part in value.split(',') {
            let pattern = part.trim();
            if pattern.is_empty()
                || pattern.len() > 80
                || !pattern
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '*' | '?'))
            {
                return err(
                    "INVALID_EXCLUDE_PATTERN",
                    format!(
                        "Invalid exclude pattern '{pattern}': use skill-name characters plus '*' and '?'"
                    ),
                );
            }
            if !patterns.iter().any(|existing| existing == pattern) {
                patterns.push(pattern.to_string());
            }
        }
    }
    Ok(patterns)
}
fn glob_matches(pattern: &str, name: &str) -> bool {
    let pattern = pattern.as_bytes();
    let name = name.as_bytes();
    let mut matches = vec![vec![false; name.len() + 1]; pattern.len() + 1];
    matches[0][0] = true;
    for i in 1..=pattern.len() {
        if pattern[i - 1] == b'*' {
            matches[i][0] = matches[i - 1][0];
        }
        for j in 1..=name.len() {
            matches[i][j] = match pattern[i - 1] {
                b'*' => matches[i - 1][j] || matches[i][j - 1],
                b'?' => matches[i - 1][j - 1],
                literal => literal == name[j - 1] && matches[i - 1][j - 1],
            };
        }
    }
    matches[pattern.len()][name.len()]
}
fn excluded_by(name: &str, patterns: &[String]) -> bool {
    patterns.iter().any(|pattern| glob_matches(pattern, name))
}

fn list_available_skills(a: &AddArgs, excludes: &[String]) -> Result<Output> {
    if !a.skills.is_empty()
        || a.all
        || !a.agents.is_empty()
        || a.skip_existing
        || a.scope.global
        || a.scope.project
        || a.confirm.dry_run
        || a.confirm.yes
        || a.confirm.plan_hash.is_some()
    {
        return err(
            "LIST_ARGUMENT_CONFLICT",
            "--list only accepts source, --subdir, --ref, --exclude and --json",
        );
    }
    let acquired = acquire(&a.source, a.git_ref.as_deref(), None)?;
    let discovered = discover_all(
        &acquired.repo,
        a.subdir.as_deref(),
        acquired.commit.as_deref(),
        &acquired.original_source,
    )?;
    if discovered.is_empty() {
        return err("SKILL_NOT_FOUND", "No skills were found in the source");
    }
    let available: Vec<Value> = discovered
        .iter()
        .filter(|(name, _)| !excluded_by(name, excludes))
        .map(|(name, skill)| {
            let description = read_skill_meta(&skill.dir)?.1;
            Ok(json!({
                "name": name,
                "description": description,
                "path": skill.relative_dir.replace('\\', "/"),
            }))
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(Output::new(json!({"available": available})))
}
fn finish_add_noop(
    plan: Plan,
    agents: &[String],
    skipped: &[String],
    confirm: &ConfirmArgs,
) -> Result<Output> {
    let scope = plan.scope;
    match approve(confirm, plan.clone(), "skill add")? {
        Gate::Dry(plan) => Ok(Output::planned_with(
            plan,
            json!({"applied": false, "skills": [], "skipped": skipped}),
        )),
        Gate::Applied => Ok(Output::new(json!({
            "applied": true, "plan_hash": plan.hash, "skills": [], "agents": agents,
            "scope": scope, "actions": [], "skipped": skipped,
        }))),
    }
}

struct StagedEntity {
    canonical: PathBuf,
    stage: PathBuf,
    backup: PathBuf,
    overwrite: bool,
}
struct CommittedEntity {
    canonical: PathBuf,
    backup: PathBuf,
    overwrite: bool,
}

fn add_skills(env: &Env, a: AddArgs) -> Result<Output> {
    let excludes = parse_exclude_patterns(&a.excludes)?;
    if a.list {
        return list_available_skills(&a, &excludes);
    }

    let scope = a.scope.one()?;
    if a.all && !a.skills.is_empty() {
        return err(
            "SELECTION_CONFLICT",
            "--all and --skill cannot be used together",
        );
    }
    if !a.all && a.skills.is_empty() {
        return err("SKILL_REQUIRED", "Select skills with --skill or --all");
    }
    if a.agents.is_empty() {
        return err(
            "AGENT_REQUIRED",
            "Specify at least one target Agent with --agent",
        );
    }
    let mut agents = Vec::new();
    for id in &a.agents {
        agents.push(find_agent(id)?.id);
    }
    agents.sort();
    agents.dedup();
    let mut wanted = a.skills.clone();
    wanted.sort();
    wanted.dedup();
    if !a.all {
        for name in &wanted {
            safe_name(name)?;
            if excluded_by(name, &excludes) {
                return err(
                    "SELECTION_CONFLICT",
                    format!("Skill '{name}' is both selected and excluded"),
                );
            }
        }
    }
    let acquired = acquire(&a.source, a.git_ref.as_deref(), None)?;
    let commit = acquired.commit.as_deref();
    let mut found = if a.all {
        let mut discovered = discover_all(
            &acquired.repo,
            a.subdir.as_deref(),
            commit,
            &acquired.original_source,
        )?;
        if discovered.is_empty() {
            return err("SKILL_NOT_FOUND", "No skills were found in the source");
        }
        discovered.retain(|name, _| !excluded_by(name, &excludes));
        discovered
    } else {
        discover(
            &acquired.repo,
            &wanted,
            a.subdir.as_deref(),
            commit,
            &acquired.original_source,
        )?
    };
    for skill in found.values_mut() {
        skill.sha256 = hash_dir(&skill.dir)?;
    }
    let store = env.store(scope);
    if found.is_empty() {
        let plan = make_plan(scope, Vec::new());
        return finish_add_noop(plan, &agents, &[], &a.confirm);
    }

    let mut agent_roots = Vec::new();
    for id in &agents {
        let def = find_agent(id)?;
        let root = required_agent_root(env, &def, scope)?;
        let identity = fs::canonicalize(&root).unwrap_or_else(|_| lexical_path(&root));
        agent_roots.push((id.clone(), root, identity));
    }
    let store_identity = fs::canonicalize(&store).unwrap_or_else(|_| lexical_path(&store));
    let mut skipped_actions = Vec::new();
    let mut skipped_names = Vec::new();
    if a.skip_existing {
        let all_names: Vec<String> = found.keys().cloned().collect();
        for name in all_names {
            let exists = fs::symlink_metadata(store.join(&name)).is_ok()
                || agent_roots
                    .iter()
                    .any(|(_, root, _)| fs::symlink_metadata(root.join(&name)).is_ok());
            if exists {
                skipped_actions.push(action(
                    "skip_existing",
                    &name,
                    None,
                    None,
                    None,
                    "skip_existing",
                ));
                skipped_names.push(name.clone());
                found.remove(&name);
            }
        }
    }
    let installed_names: Vec<String> = found.keys().cloned().collect();
    if installed_names.is_empty() {
        let plan = make_plan_parts(scope, Vec::new(), skipped_actions);
        return finish_add_noop(plan, &agents, &skipped_names, &a.confirm);
    }

    let mut actions = Vec::new();
    for name in &installed_names {
        let found_skill = &found[name];
        let canonical = store.join(name);
        match fs::symlink_metadata(&canonical) {
            Err(_) => actions.push(action(
                "create_entity",
                name,
                None,
                Some(&canonical),
                Some(&found_skill.dir),
                "create",
            )),
            Ok(meta) => {
                if is_link_meta(&meta) || !meta.is_dir() {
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
                    if !a.all {
                        return err(
                            "CONFLICT",
                            format!("Skill '{}' already exists with different content", name),
                        );
                    }
                    let mut replace = action(
                        "overwrite_entity",
                        name,
                        None,
                        Some(&canonical),
                        Some(&found_skill.dir),
                        "replace",
                    );
                    replace.old_sha256 = Some(existing);
                    replace.new_sha256 = Some(found_skill.sha256.clone());
                    actions.push(replace);
                }
            }
        }
    }

    let mut planned_links = BTreeSet::new();
    for name in &installed_names {
        let canonical = store.join(name);
        for (id, root, identity) in &agent_roots {
            if identity == &store_identity {
                continue;
            }
            if !planned_links.insert((identity.clone(), name.clone())) {
                continue;
            }
            let link = root.join(name);
            match fs::symlink_metadata(&link) {
                Err(_) => actions.push(action(
                    "link",
                    name,
                    Some(id),
                    Some(&link),
                    Some(&canonical),
                    "create",
                )),
                Ok(meta) if is_link_meta(&meta) && points_to(&link, &canonical) => {}
                Ok(_) => {
                    return err(
                        "CONFLICT",
                        format!("Unmanaged target already exists: {}", link.display()),
                    )
                }
            }
        }
    }

    let plan = make_plan_parts(scope, actions, skipped_actions);
    match approve(&a.confirm, plan.clone(), "skill add")? {
        Gate::Dry(plan) => {
            return Ok(Output::planned_with(
                plan,
                json!({"applied": false, "skills": installed_names, "skipped": skipped_names}),
            ))
        }
        Gate::Applied => {}
    }

    let mut lock = load_lock(env, scope)?;
    let pid = std::process::id();
    let mut prepared: Vec<StagedEntity> = Vec::new();
    for act in &plan.actions {
        if act.kind != "create_entity" && act.kind != "overwrite_entity" {
            continue;
        }
        let Some(source) = act.target.as_deref().map(PathBuf::from) else {
            continue;
        };
        let Some(canonical) = act.path.as_deref().map(PathBuf::from) else {
            continue;
        };
        let stage = store.join(format!(".{}.stage-{pid}", act.skill));
        let backup = store.join(format!(".{}.backup-{pid}", act.skill));
        if fs::symlink_metadata(&backup).is_ok() {
            let mut cleanup_failures = Vec::new();
            for pending in &prepared {
                if let Err(error) = remove_tree(&pending.stage) {
                    cleanup_failures.push(format!(
                        "{}: {}",
                        pending.stage.display(),
                        error.message
                    ));
                }
            }
            let mut message = format!(
                "A recovery backup already exists and was not overwritten: {}",
                backup.display()
            );
            if !cleanup_failures.is_empty() {
                message.push_str(&format!(
                    "; staged path cleanup incomplete: {}",
                    cleanup_failures.join("; ")
                ));
            }
            return err("PARTIAL_FAILURE", message);
        }
        let stage_result = (|| -> Result<()> {
            remove_tree(&stage)?;
            fs::create_dir_all(&store).map_err(ioerr("STORE_CREATE_FAILED"))?;
            copy_tree(&source, &stage)
        })();
        if let Err(error) = stage_result {
            let mut cleanup_failures = Vec::new();
            for pending in &prepared {
                if let Err(cleanup_error) = remove_tree(&pending.stage) {
                    cleanup_failures.push(format!(
                        "{}: {}",
                        pending.stage.display(),
                        cleanup_error.message
                    ));
                }
            }
            if let Err(cleanup_error) = remove_tree(&stage) {
                cleanup_failures.push(format!("{}: {}", stage.display(), cleanup_error.message));
            }
            let message = if cleanup_failures.is_empty() {
                format!("{}; no entities were committed", error.message)
            } else {
                format!(
                    "{}; no entities were committed; cleanup incomplete: {}",
                    error.message,
                    cleanup_failures.join("; ")
                )
            };
            return Err(CliError {
                code: if cleanup_failures.is_empty() {
                    error.code
                } else {
                    "PARTIAL_FAILURE"
                },
                message,
                exit: error.exit,
            });
        }
        prepared.push(StagedEntity {
            canonical,
            stage,
            backup,
            overwrite: act.kind == "overwrite_entity",
        });
    }

    let mut committed: Vec<CommittedEntity> = Vec::new();
    let mut protected_backups = BTreeSet::new();
    let mut created_links: Vec<PathBuf> = Vec::new();
    let mut failure: Option<CliError> = None;
    for entity in &prepared {
        if entity.overwrite {
            match fs::symlink_metadata(&entity.canonical) {
                Ok(meta) if meta.is_dir() && !is_link_meta(&meta) => {}
                _ => {
                    failure = Some(CliError {
                        code: "CONFLICT",
                        message: format!(
                            "Canonical target changed: {}",
                            entity.canonical.display()
                        ),
                        exit: 1,
                    });
                    break;
                }
            }
            if let Err(error) = fs::rename(&entity.canonical, &entity.backup) {
                failure = Some(ioerr("INSTALL_FAILED")(error));
                break;
            }
            if let Err(error) = fs::rename(&entity.stage, &entity.canonical) {
                let install_error = ioerr("INSTALL_FAILED")(error);
                failure = Some(match fs::rename(&entity.backup, &entity.canonical) {
                    Ok(()) => install_error,
                    Err(restore_error) => {
                        protected_backups.insert(entity.backup.clone());
                        CliError {
                            code: "PARTIAL_FAILURE",
                            message: format!(
                                "{}; could not restore old content from {}: {}",
                                install_error.message,
                                entity.backup.display(),
                                restore_error
                            ),
                            exit: 1,
                        }
                    }
                });
                break;
            }
        } else {
            if fs::symlink_metadata(&entity.canonical).is_ok() {
                failure = Some(CliError {
                    code: "CONFLICT",
                    message: format!(
                        "Canonical target already exists: {}",
                        entity.canonical.display()
                    ),
                    exit: 1,
                });
                break;
            }
            if let Err(error) =
                fs::rename(&entity.stage, &entity.canonical).map_err(ioerr("INSTALL_FAILED"))
            {
                failure = Some(error);
                break;
            }
        }
        committed.push(CommittedEntity {
            canonical: entity.canonical.clone(),
            backup: entity.backup.clone(),
            overwrite: entity.overwrite,
        });
    }

    if failure.is_none() {
        for act in &plan.actions {
            if act.kind != "link" {
                continue;
            }
            let Some(link) = act.path.as_deref().map(PathBuf::from) else {
                continue;
            };
            let Some(target) = act.target.as_deref().map(PathBuf::from) else {
                continue;
            };
            match fs::symlink_metadata(&link) {
                Err(_) => match create_link(&target, &link) {
                    Ok(()) => created_links.push(link),
                    Err(error) => {
                        failure = Some(error);
                        break;
                    }
                },
                Ok(meta) if is_link_meta(&meta) && points_to(&link, &target) => {}
                Ok(_) => {
                    failure = Some(CliError {
                        code: "CONFLICT",
                        message: format!("Unmanaged target already exists: {}", link.display()),
                        exit: 1,
                    });
                    break;
                }
            }
        }
    }

    if failure.is_none() {
        for name in &installed_names {
            let skill = &found[name];
            let mut who = lock
                .skills
                .get(name)
                .map(|entry| entry.agents.clone())
                .unwrap_or_default();
            who.extend(agents.clone());
            who.sort();
            who.dedup();
            lock.skills.insert(
                name.clone(),
                LockEntry {
                    source: skill.source.clone(),
                    git_ref: a.git_ref.clone(),
                    commit: skill.commit.clone(),
                    sha256: skill.sha256.clone(),
                    skill_path: Some(skill.relative_dir.clone()),
                    agents: who,
                },
            );
        }
        if let Err(error) = write_lock(env, scope, &lock) {
            failure = Some(error);
        }
    }

    if let Some(error) = failure {
        let mut rollback_failures = Vec::new();
        for link in created_links.iter().rev() {
            if let Err(rollback_error) = remove_link(link) {
                rollback_failures.push(format!(
                    "could not remove new link {}: {}",
                    link.display(),
                    rollback_error.message
                ));
            }
        }
        for entity in committed.iter().rev() {
            if let Err(rollback_error) = remove_tree(&entity.canonical) {
                rollback_failures.push(format!(
                    "could not remove new content {}: {}",
                    entity.canonical.display(),
                    rollback_error.message
                ));
                if entity.overwrite {
                    protected_backups.insert(entity.backup.clone());
                }
                continue;
            }
            if entity.overwrite {
                if let Err(restore_error) = fs::rename(&entity.backup, &entity.canonical) {
                    protected_backups.insert(entity.backup.clone());
                    rollback_failures.push(format!(
                        "could not restore old content to {} from {}: {}",
                        entity.canonical.display(),
                        entity.backup.display(),
                        restore_error
                    ));
                }
            }
        }
        for entity in &prepared {
            if let Err(cleanup_error) = remove_tree(&entity.stage) {
                rollback_failures.push(format!(
                    "could not remove staging path {}: {}",
                    entity.stage.display(),
                    cleanup_error.message
                ));
            }
            if !protected_backups.contains(&entity.backup) {
                if let Err(cleanup_error) = remove_tree(&entity.backup) {
                    rollback_failures.push(format!(
                        "could not remove backup path {}: {}",
                        entity.backup.display(),
                        cleanup_error.message
                    ));
                }
            }
        }
        let mut message = if rollback_failures.is_empty() {
            format!(
                "{}; rolled back paths changed by this operation",
                error.message
            )
        } else {
            format!(
                "{}; rollback incomplete: {}",
                error.message,
                rollback_failures.join("; ")
            )
        };
        if !protected_backups.is_empty() {
            message.push_str(&format!(
                "; retained backups: {}",
                protected_backups
                    .iter()
                    .map(|path| path.display().to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        return Err(CliError {
            code: "PARTIAL_FAILURE",
            message,
            exit: error.exit,
        });
    }

    let mut cleanup_failures = Vec::new();
    for entity in &prepared {
        if let Err(error) = remove_tree(&entity.stage) {
            cleanup_failures.push(format!("{}: {}", entity.stage.display(), error.message));
        }
        if let Err(error) = remove_tree(&entity.backup) {
            cleanup_failures.push(format!("{}: {}", entity.backup.display(), error.message));
        }
    }
    if !cleanup_failures.is_empty() {
        return err(
            "PARTIAL_FAILURE",
            format!(
                "Skill installation applied, but temporary path cleanup failed: {}",
                cleanup_failures.join("; ")
            ),
        );
    }
    Ok(Output::new(json!({
        "applied": true, "plan_hash": plan.hash, "skills": installed_names,
        "agents": agents, "scope": scope, "actions": plan.actions,
        "skipped": skipped_names,
    })))
}

struct OwnershipUpdate {
    skill: String,
    agent: String,
    sha256: String,
    canonical: PathBuf,
}
struct AdoptionItem {
    name: String,
    origin: PathBuf,
    canonical: PathBuf,
    source_hash: String,
    existing_hash: Option<String>,
}
struct ManagedAdoption {
    name: String,
    canonical: PathBuf,
    sha256: String,
}
struct AdoptionSkip {
    skill: String,
    code: &'static str,
    message: String,
    path: Option<PathBuf>,
}
struct AdoptionScan {
    items: Vec<AdoptionItem>,
    already_managed: Vec<ManagedAdoption>,
    skipped: Vec<AdoptionSkip>,
    ignored_count: usize,
    root_is_store: bool,
}

fn same_directory(left: &Path, right: &Path) -> bool {
    if lexical_path(left) == lexical_path(right) {
        return true;
    }
    matches!(
        (fs::canonicalize(left), fs::canonicalize(right)),
        (Ok(left), Ok(right)) if left == right
    )
}
fn adoption_lock_needs_update(lock: &LockFile, update: &OwnershipUpdate) -> bool {
    match lock.skills.get(&update.skill) {
        None => true,
        Some(entry) => !lock_entry_has_agent(entry, &update.agent) || entry.sha256 != update.sha256,
    }
}
fn apply_ownership_updates(lock: &mut LockFile, updates: &[OwnershipUpdate]) {
    for update in updates {
        if let Some(entry) = lock.skills.get_mut(&update.skill) {
            entry.sha256 = update.sha256.clone();
            if !lock_entry_has_agent(entry, &update.agent) {
                entry.agents.push(update.agent.clone());
                entry.agents.sort();
                entry.agents.dedup();
            }
        } else {
            lock.skills.insert(
                update.skill.clone(),
                LockEntry {
                    source: update.canonical.display().to_string(),
                    git_ref: None,
                    commit: None,
                    sha256: update.sha256.clone(),
                    skill_path: None,
                    agents: vec![update.agent.clone()],
                },
            );
        }
    }
}
fn ownership_action(update: &OwnershipUpdate, lock_path: &Path) -> Action {
    action(
        "record_ownership",
        &update.skill,
        Some(&update.agent),
        Some(lock_path),
        None,
        "update_lock",
    )
}
fn skipped_skill_json(skipped: &[AdoptionSkip]) -> Vec<Value> {
    skipped
        .iter()
        .map(|item| {
            json!({
                "skill": item.skill,
                "code": item.code,
                "message": item.message,
                "path": item.path,
            })
        })
        .collect()
}
fn scan_agent_adoptions(env: &Env, def: &AgentDef, scope: Scope) -> Result<AdoptionScan> {
    let store = env.store(scope);
    let root = required_agent_root(env, def, scope)?;
    let root_meta = fs::metadata(&root).map_err(|error| {
        if error.kind() == io::ErrorKind::NotFound {
            CliError {
                code: "AGENT_ROOT_NOT_FOUND",
                message: format!("Agent skills root does not exist: {}", root.display()),
                exit: 1,
            }
        } else {
            ioerr("AGENT_ROOT_READ_FAILED")(error)
        }
    })?;
    if !root_meta.is_dir() {
        return err(
            "AGENT_ROOT_NOT_DIRECTORY",
            format!("Agent skills root is not a directory: {}", root.display()),
        );
    }
    if same_directory(&root, &store) {
        return Ok(AdoptionScan {
            items: Vec::new(),
            already_managed: Vec::new(),
            skipped: Vec::new(),
            ignored_count: 0,
            root_is_store: true,
        });
    }
    let mut entries = Vec::new();
    for entry in fs::read_dir(&root).map_err(ioerr("AGENT_ROOT_READ_FAILED"))? {
        entries.push(entry.map_err(ioerr("AGENT_ROOT_READ_FAILED"))?);
    }
    entries.sort_by_key(|entry| entry.file_name());

    let mut items = Vec::new();
    let mut already_managed = Vec::new();
    let mut skipped = Vec::new();
    let mut ignored_count = 0;
    for entry in entries {
        let origin = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') {
            ignored_count += 1;
            continue;
        }
        let meta = fs::symlink_metadata(&origin).map_err(ioerr("AGENT_ROOT_READ_FAILED"))?;
        if is_link_meta(&meta) {
            if let Err(error) = safe_name(&name) {
                skipped.push(AdoptionSkip {
                    skill: name,
                    code: error.code,
                    message: error.message,
                    path: Some(origin),
                });
                continue;
            }
            let canonical = store.join(&name);
            if !points_to(&origin, &canonical) {
                skipped.push(AdoptionSkip {
                    skill: name,
                    code: "UNMANAGED_LINK",
                    message: "Selected location is a link to an unrelated target".into(),
                    path: Some(origin),
                });
                continue;
            }
            let target_is_entity = fs::symlink_metadata(&canonical)
                .map(|meta| meta.is_dir() && !is_link_meta(&meta))
                .unwrap_or(false);
            if !target_is_entity {
                skipped.push(AdoptionSkip {
                    skill: name,
                    code: "MISSING_ENTITY",
                    message: "Managed link points to a missing or invalid canonical entity".into(),
                    path: Some(origin),
                });
                continue;
            }
            match hash_dir(&canonical) {
                Ok(sha256) => already_managed.push(ManagedAdoption {
                    name,
                    canonical,
                    sha256,
                }),
                Err(error) => skipped.push(AdoptionSkip {
                    skill: name,
                    code: error.code,
                    message: error.message,
                    path: Some(origin),
                }),
            }
            continue;
        }
        if !meta.is_dir() {
            ignored_count += 1;
            continue;
        }
        match fs::symlink_metadata(origin.join("SKILL.md")) {
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                ignored_count += 1;
                continue;
            }
            Err(error) => {
                skipped.push(AdoptionSkip {
                    skill: name,
                    code: "SKILL_READ_FAILED",
                    message: error.to_string(),
                    path: Some(origin),
                });
                continue;
            }
        }
        if let Err(error) = read_skill_meta(&origin) {
            skipped.push(AdoptionSkip {
                skill: name,
                code: error.code,
                message: error.message,
                path: Some(origin),
            });
            continue;
        }
        let source_hash = match hash_dir(&origin) {
            Ok(hash) => hash,
            Err(error) => {
                skipped.push(AdoptionSkip {
                    skill: name,
                    code: error.code,
                    message: error.message,
                    path: Some(origin),
                });
                continue;
            }
        };
        let canonical = store.join(&name);
        let existing_hash = match fs::symlink_metadata(&canonical) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => None,
            Err(error) => {
                skipped.push(AdoptionSkip {
                    skill: name,
                    code: "CONFLICT",
                    message: error.to_string(),
                    path: Some(origin),
                });
                continue;
            }
            Ok(meta) if meta.is_dir() && !is_link_meta(&meta) => match hash_dir(&canonical) {
                Ok(hash) => Some(hash),
                Err(error) => {
                    skipped.push(AdoptionSkip {
                        skill: name,
                        code: error.code,
                        message: error.message,
                        path: Some(origin),
                    });
                    continue;
                }
            },
            Ok(_) => {
                skipped.push(AdoptionSkip {
                    skill: name,
                    code: "CONFLICT",
                    message: "Canonical target is not a regular skill directory".into(),
                    path: Some(origin),
                });
                continue;
            }
        };
        if let Some(hash) = &existing_hash {
            if hash != &source_hash {
                skipped.push(AdoptionSkip {
                    skill: name.clone(),
                    code: "CONFLICT",
                    message: format!("Canonical skill '{}' has different content", name),
                    path: Some(origin),
                });
                continue;
            }
        }
        items.push(AdoptionItem {
            name,
            origin,
            canonical,
            source_hash,
            existing_hash,
        });
    }
    Ok(AdoptionScan {
        items,
        already_managed,
        skipped,
        ignored_count,
        root_is_store: false,
    })
}

fn adopt_all_skills(env: &Env, a: &AdoptArgs, scope: Scope, def: &AgentDef) -> Result<Output> {
    let scan = scan_agent_adoptions(env, def, scope)?;
    let lock_path = env.lock_path(scope);
    let mut lock = load_lock(env, scope)?;
    let mut updates = Vec::new();
    for item in &scan.items {
        updates.push(OwnershipUpdate {
            skill: item.name.clone(),
            agent: def.id.clone(),
            sha256: item.source_hash.clone(),
            canonical: item.canonical.clone(),
        });
    }
    for managed in &scan.already_managed {
        updates.push(OwnershipUpdate {
            skill: managed.name.clone(),
            agent: def.id.clone(),
            sha256: managed.sha256.clone(),
            canonical: managed.canonical.clone(),
        });
    }
    updates.retain(|update| adoption_lock_needs_update(&lock, update));

    let mut actions = Vec::new();
    for item in &scan.items {
        if item.existing_hash.is_none() {
            actions.push(action(
                "adopt_entity",
                &item.name,
                None,
                Some(&item.canonical),
                Some(&item.origin),
                "move_or_copy",
            ));
        }
        actions.push(action(
            "link",
            &item.name,
            Some(&def.id),
            Some(&item.origin),
            Some(&item.canonical),
            "create",
        ));
    }
    for update in &updates {
        actions.push(ownership_action(update, &lock_path));
    }
    let skipped_actions: Vec<Action> = scan
        .skipped
        .iter()
        .map(|skip| {
            action(
                "skip_adopt",
                &skip.skill,
                Some(&def.id),
                skip.path.as_deref(),
                None,
                skip.code,
            )
        })
        .collect();
    let plan = make_plan_parts(scope, actions, skipped_actions);
    let mut adopted_names: Vec<String> = scan.items.iter().map(|item| item.name.clone()).collect();
    adopted_names.sort();
    let mut managed_names: Vec<String> = scan
        .already_managed
        .iter()
        .map(|item| item.name.clone())
        .collect();
    managed_names.sort();
    let skipped_json = skipped_skill_json(&scan.skipped);
    let reason = if scan.root_is_store {
        Some("root_is_canonical_store")
    } else {
        None
    };
    let update_names: Vec<String> = updates.iter().map(|u| u.skill.clone()).collect();

    match approve(&a.confirm, plan.clone(), "skill adopt")? {
        Gate::Dry(plan) => {
            return Ok(Output::planned_with(
                plan,
                json!({
                    "applied": false,
                    "agent": def.id,
                    "scope": scope,
                    "would_adopt": adopted_names,
                    "already_managed": managed_names,
                    "skipped": skipped_json,
                    "ignored_count": scan.ignored_count,
                    "would_record_ownership": update_names,
                    "reason": reason,
                }),
            ))
        }
        Gate::Applied => {}
    }

    execute_adoptions(env, scope, &mut lock, &scan.items, &updates)?;
    Ok(Output::new(json!({
        "applied": true,
        "plan_hash": plan.hash,
        "agent": def.id,
        "scope": scope,
        "adopted": adopted_names,
        "linked": adopted_names,
        "already_managed": managed_names,
        "skipped": skipped_json,
        "ignored_count": scan.ignored_count,
        "ownership_recorded": update_names,
        "reason": reason,
        "actions": plan.actions,
    })))
}

fn adopt_single_skill(
    env: &Env,
    a: &AdoptArgs,
    scope: Scope,
    def: &AgentDef,
    skill: &str,
) -> Result<Output> {
    safe_name(skill)?;
    let store = env.store(scope);
    let canonical = store.join(skill);
    let origin = required_agent_root(env, def, scope)?.join(skill);
    let meta = fs::symlink_metadata(&origin).map_err(|_| CliError {
        code: "SKILL_NOT_FOUND",
        message: format!(
            "Skill '{}' was not found for agent '{}'",
            skill, a.from_agent
        ),
        exit: 1,
    })?;
    let mut lock = load_lock(env, scope)?;
    let lock_path = env.lock_path(scope);
    if is_link_meta(&meta) {
        if points_to(&origin, &canonical) {
            let target_is_entity = fs::symlink_metadata(&canonical)
                .map(|meta| meta.is_dir() && !is_link_meta(&meta))
                .unwrap_or(false);
            if !target_is_entity {
                return err(
                    "MISSING_ENTITY",
                    "Managed link points to a missing or invalid canonical entity",
                );
            }
            let sha256 = hash_dir(&canonical)?;
            let update = OwnershipUpdate {
                skill: skill.to_string(),
                agent: def.id.clone(),
                sha256,
                canonical: canonical.clone(),
            };
            let updates = if adoption_lock_needs_update(&lock, &update) {
                vec![update]
            } else {
                Vec::new()
            };
            if updates.is_empty() {
                return Ok(Output::new(
                    json!({"adopted": false, "already_managed": true, "skill": skill}),
                ));
            }
            let actions = updates
                .iter()
                .map(|update| ownership_action(update, &lock_path))
                .collect();
            let plan = make_plan(scope, actions);
            match approve(&a.confirm, plan.clone(), "skill adopt")? {
                Gate::Dry(p) => {
                    return Ok(Output::planned_with(
                        p,
                        json!({"adopted": false, "already_managed": true, "skill": skill, "scope": scope}),
                    ))
                }
                Gate::Applied => {}
            }
            execute_adoptions(env, scope, &mut lock, &[], &updates)?;
            let ownership_recorded: Vec<String> =
                updates.iter().map(|update| update.skill.clone()).collect();
            return Ok(Output::new(json!({
                "adopted": false,
                "already_managed": true,
                "skill": skill,
                "scope": scope,
                "ownership_recorded": ownership_recorded,
                "actions": plan.actions,
            })));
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
                format!("Skill '{}' already exists with different content", skill),
            );
        }
    }
    let item = AdoptionItem {
        name: skill.to_string(),
        origin: origin.clone(),
        canonical: canonical.clone(),
        source_hash: source_hash.clone(),
        existing_hash,
    };
    let update = OwnershipUpdate {
        skill: skill.to_string(),
        agent: def.id.clone(),
        sha256: source_hash.clone(),
        canonical: canonical.clone(),
    };
    let updates = if adoption_lock_needs_update(&lock, &update) {
        vec![update]
    } else {
        Vec::new()
    };
    let mut actions = Vec::new();
    if item.existing_hash.is_none() {
        actions.push(action(
            "adopt_entity",
            skill,
            None,
            Some(&canonical),
            Some(&origin),
            "move_or_copy",
        ));
    }
    actions.push(action(
        "link",
        skill,
        Some(&def.id),
        Some(&origin),
        Some(&canonical),
        "create",
    ));
    for update in &updates {
        actions.push(ownership_action(update, &lock_path));
    }
    let plan = make_plan(scope, actions);
    match approve(&a.confirm, plan.clone(), "skill adopt")? {
        Gate::Dry(p) => return Ok(Output::planned(p)),
        Gate::Applied => {}
    }
    execute_adoptions(env, scope, &mut lock, &[item], &updates)?;
    let ownership_recorded: Vec<String> =
        updates.iter().map(|update| update.skill.clone()).collect();
    Ok(Output::new(json!({
        "adopted": true,
        "skill": skill,
        "sha256": source_hash,
        "scope": scope,
        "ownership_recorded": ownership_recorded,
        "actions": plan.actions,
    })))
}

fn adopt_skill(env: &Env, a: AdoptArgs) -> Result<Output> {
    let scope = a.scope.one()?;
    let def = find_agent(&a.from_agent)?;
    match (a.all, a.skill.as_deref()) {
        (true, Some(_)) => err(
            "SELECTION_CONFLICT",
            "--all and a skill name cannot be used together",
        ),
        (false, None) => err("SKILL_REQUIRED", "Provide a skill name or --all"),
        (true, None) => adopt_all_skills(env, &a, scope, &def),
        (false, Some(skill)) => adopt_single_skill(env, &a, scope, &def, skill),
    }
}

enum AdoptUndo {
    RemoveLink(PathBuf),
    MovePath { from: PathBuf, to: PathBuf },
    RemoveEntity(PathBuf),
}

fn execute_adoptions(
    env: &Env,
    scope: Scope,
    lock: &mut LockFile,
    items: &[AdoptionItem],
    updates: &[OwnershipUpdate],
) -> Result<()> {
    if items.is_empty() && updates.is_empty() {
        return Ok(());
    }
    let store = env.store(scope);
    let pid = std::process::id();
    let mut undo = Vec::new();
    let mut temp_paths = Vec::new();
    let mut backups = Vec::new();
    let mut failure: Option<CliError> = None;

    if !items.is_empty() {
        if let Err(error) = fs::create_dir_all(&store).map_err(ioerr("STORE_CREATE_FAILED")) {
            failure = Some(error);
        }
    }
    for item in items {
        if failure.is_some() {
            break;
        }
        let backup = item
            .origin
            .parent()
            .unwrap()
            .join(format!(".{}.adopted-{pid}", item.name));
        if fs::symlink_metadata(&backup).is_ok() {
            failure = Some(CliError {
                code: "CONFLICT",
                message: format!("Adoption backup already exists: {}", backup.display()),
                exit: 1,
            });
            break;
        }
        if item.existing_hash.is_some() {
            if let Err(error) = fs::rename(&item.origin, &backup) {
                failure = Some(ioerr("ADOPT_FAILED")(error));
                break;
            }
            undo.push(AdoptUndo::MovePath {
                from: backup.clone(),
                to: item.origin.clone(),
            });
            backups.push(backup);
            if let Err(error) = create_link(&item.canonical, &item.origin) {
                failure = Some(error);
                break;
            }
            undo.push(AdoptUndo::RemoveLink(item.origin.clone()));
        } else if fs::rename(&item.origin, &item.canonical).is_ok() {
            undo.push(AdoptUndo::MovePath {
                from: item.canonical.clone(),
                to: item.origin.clone(),
            });
            if let Err(error) = create_link(&item.canonical, &item.origin) {
                failure = Some(error);
                break;
            }
            undo.push(AdoptUndo::RemoveLink(item.origin.clone()));
        } else {
            let stage = store.join(format!(".{}.adopt-stage-{pid}", item.name));
            temp_paths.push(stage.clone());
            if let Err(error) = remove_tree(&stage) {
                failure = Some(error);
                break;
            }
            if let Err(error) = copy_tree(&item.origin, &stage) {
                failure = Some(error);
                break;
            }
            match hash_dir(&stage) {
                Ok(copied) if copied == item.source_hash => {}
                Ok(_) => {
                    failure = Some(CliError {
                        code: "COPY_VERIFY_FAILED",
                        message: "Copied skill hash mismatch".into(),
                        exit: 1,
                    });
                    break;
                }
                Err(error) => {
                    failure = Some(error);
                    break;
                }
            }
            if let Err(error) = fs::rename(&stage, &item.canonical) {
                failure = Some(ioerr("ADOPT_FAILED")(error));
                break;
            }
            undo.push(AdoptUndo::RemoveEntity(item.canonical.clone()));
            if let Err(error) = fs::rename(&item.origin, &backup) {
                failure = Some(ioerr("ADOPT_FAILED")(error));
                break;
            }
            undo.push(AdoptUndo::MovePath {
                from: backup.clone(),
                to: item.origin.clone(),
            });
            backups.push(backup);
            if let Err(error) = create_link(&item.canonical, &item.origin) {
                failure = Some(error);
                break;
            }
            undo.push(AdoptUndo::RemoveLink(item.origin.clone()));
        }
    }

    if failure.is_none() && !updates.is_empty() {
        apply_ownership_updates(lock, updates);
        if let Err(error) = write_lock(env, scope, lock) {
            failure = Some(error);
        }
    }

    if let Some(error) = failure {
        let mut rollback_failures = Vec::new();
        for action in undo.iter().rev() {
            match action {
                AdoptUndo::RemoveLink(path) => {
                    if let Err(rollback_error) = remove_link(path) {
                        rollback_failures.push(format!(
                            "could not remove new link {}: {}",
                            path.display(),
                            rollback_error.message
                        ));
                    }
                }
                AdoptUndo::MovePath { from, to } => {
                    if let Err(rollback_error) = fs::rename(from, to) {
                        rollback_failures.push(format!(
                            "could not restore {} from {}: {}",
                            to.display(),
                            from.display(),
                            rollback_error
                        ));
                    }
                }
                AdoptUndo::RemoveEntity(path) => {
                    if let Err(rollback_error) = remove_tree(path) {
                        rollback_failures.push(format!(
                            "could not remove new canonical entity {}: {}",
                            path.display(),
                            rollback_error.message
                        ));
                    }
                }
            }
        }
        for path in &temp_paths {
            if let Err(cleanup_error) = remove_tree(path) {
                rollback_failures.push(format!(
                    "could not remove staging path {}: {}",
                    path.display(),
                    cleanup_error.message
                ));
            }
        }
        let retained: Vec<String> = backups
            .iter()
            .filter(|path| fs::symlink_metadata(path).is_ok())
            .map(|path| path.display().to_string())
            .collect();
        let mut message = if rollback_failures.is_empty() {
            format!("{}; rolled back adoption steps", error.message)
        } else {
            format!(
                "{}; rollback incomplete: {}",
                error.message,
                rollback_failures.join("; ")
            )
        };
        if !retained.is_empty() {
            message.push_str(&format!("; retained paths: {}", retained.join(", ")));
        }
        return Err(CliError {
            code: "PARTIAL_FAILURE",
            message,
            exit: error.exit,
        });
    }

    let mut cleanup_failures = Vec::new();
    for path in &backups {
        if let Err(error) = remove_tree(path) {
            cleanup_failures.push(format!("{}: {}", path.display(), error.message));
        }
    }
    for path in &temp_paths {
        if let Err(error) = remove_tree(path) {
            cleanup_failures.push(format!("{}: {}", path.display(), error.message));
        }
    }
    if !cleanup_failures.is_empty() {
        return err(
            "PARTIAL_FAILURE",
            format!(
                "Adoption applied, but cleanup of old copies failed: {}",
                cleanup_failures.join("; ")
            ),
        );
    }
    Ok(())
}

fn managed_links(env: &Env, scope: Scope, skill: &str) -> Result<Vec<(String, PathBuf)>> {
    let store = env.store(scope);
    let mut out = Vec::new();
    for def in all_agents() {
        let Some(root) = env.agent_root(&def, scope) else {
            continue;
        };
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
            let agent_def = find_agent(id)?;
            let p = required_agent_root(env, &agent_def, scope)?.join(name);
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

fn has_program(def: &AgentDef) -> bool {
    def.commands.iter().any(|command| which(command).is_some())
}
fn agent_reference_matches(reference: &str, id: &str) -> bool {
    reference == id
        || find_agent(reference)
            .map(|def| def.id == id)
            .unwrap_or(false)
}
fn lock_entry_has_agent(entry: &LockEntry, id: &str) -> bool {
    entry
        .agents
        .iter()
        .any(|reference| agent_reference_matches(reference, id))
}
fn push_unresolved(
    out: &mut Vec<Value>,
    seen: &mut BTreeSet<String>,
    code: &str,
    message: &str,
    skill: &str,
    agent: Option<&str>,
    path: Option<&Path>,
) {
    let key = format!(
        "{code}|{skill}|{}|{}",
        agent.unwrap_or(""),
        path.map(|p| p.display().to_string()).unwrap_or_default()
    );
    if seen.insert(key) {
        out.push(json!({
            "code": code, "message": message, "skill": skill,
            "agent": agent, "path": path.map(|p| p.display().to_string()),
        }));
    }
}

struct CleanRoot {
    path: PathBuf,
    physical: PathBuf,
    installed: bool,
}
struct CleanRemovedLink {
    path: PathBuf,
    skill: String,
    physical_root: PathBuf,
    status: &'static str,
}
struct CleanDrop {
    link: PathBuf,
    skill: String,
    agent: String,
    reference: String,
}

fn clean_skills(env: &Env, a: CleanArgs) -> Result<Output> {
    let scope = a.scope.one()?;
    let filter = match &a.agent {
        Some(id) => Some(find_agent(id)?.id),
        None => None,
    };
    let all = all_agents();
    let selected: Vec<&AgentDef> = all
        .iter()
        .filter(|def| filter.as_ref().map(|id| id == &def.id).unwrap_or(true))
        .collect();
    let store = env.store(scope);
    let store_id = fs::canonicalize(&store).unwrap_or_else(|_| lexical_path(&store));
    let lock_path = env.lock_path(scope);
    let mut installed_roots = BTreeSet::new();
    for def in &all {
        if !has_program(def) {
            continue;
        }
        if let Some(root) = env.agent_root(def, scope) {
            if let Ok(physical) = fs::canonicalize(&root) {
                installed_roots.insert(physical);
            }
        }
    }
    let roots: Vec<Option<CleanRoot>> = selected
        .iter()
        .map(|def| {
            env.agent_root(def, scope).map(|path| {
                let physical = fs::canonicalize(&path).unwrap_or_else(|_| lexical_path(&path));
                CleanRoot {
                    path,
                    physical,
                    installed: has_program(def),
                }
            })
        })
        .collect();

    let lock = load_lock(env, scope)?;
    let mut unresolved = Vec::new();
    let mut unresolved_seen = BTreeSet::new();
    let mut scan_failures = Vec::new();
    let mut removed_links = Vec::new();
    let mut seen_unlinks = BTreeSet::new();
    for (def, root) in selected.iter().zip(roots.iter()) {
        let Some(root) = root else {
            continue;
        };
        if root.physical == store_id {
            continue;
        }
        let entries = match fs::read_dir(&root.path) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(error) => {
                scan_failures.push(format!("{}: {error}", root.path.display()));
                continue;
            }
        };
        for entry in entries {
            let entry = match entry {
                Ok(entry) => entry,
                Err(error) => {
                    scan_failures.push(format!("{}: {error}", root.path.display()));
                    continue;
                }
            };
            let path = entry.path();
            let meta = match fs::symlink_metadata(&path) {
                Ok(meta) => meta,
                Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
                Err(error) => {
                    scan_failures.push(format!("{}: {error}", path.display()));
                    continue;
                }
            };
            if !is_link_meta(&meta) {
                continue;
            }
            let Some(name) = path
                .file_name()
                .and_then(|name| name.to_str())
                .map(str::to_string)
            else {
                continue;
            };
            let Some(entry) = lock.skills.get(&name) else {
                continue;
            };
            if !lock_entry_has_agent(entry, &def.id) {
                continue;
            }
            let canonical = store.join(&name);
            if !points_to(&path, &canonical) {
                continue;
            }
            let target_is_entity = fs::symlink_metadata(&canonical)
                .map(|meta| meta.is_dir() && !is_link_meta(&meta))
                .unwrap_or(false);
            let remove_broken = !target_is_entity;
            let remove_live = !root.installed && !installed_roots.contains(&root.physical);
            if (remove_broken || remove_live)
                && seen_unlinks.insert((root.physical.clone(), name.clone()))
            {
                if remove_broken {
                    push_unresolved(
                        &mut unresolved,
                        &mut unresolved_seen,
                        "MISSING_ENTITY",
                        "Managed link points to a missing Canonical Store entity",
                        &name,
                        Some(&def.id),
                        Some(&canonical),
                    );
                }
                removed_links.push(CleanRemovedLink {
                    path,
                    skill: name,
                    physical_root: root.physical.clone(),
                    status: if remove_broken {
                        "remove_broken_link"
                    } else {
                        "remove_link"
                    },
                });
            }
        }
    }
    if !scan_failures.is_empty() {
        return err(
            "PARTIAL_FAILURE",
            format!(
                "Could not inspect Agent roots: {}",
                scan_failures.join("; ")
            ),
        );
    }

    let mut actions = Vec::new();
    for removed in &removed_links {
        let canonical = store.join(&removed.skill);
        actions.push(action(
            "unlink",
            &removed.skill,
            None,
            Some(&removed.path),
            Some(&canonical),
            removed.status,
        ));
    }

    let mut drops = Vec::new();
    let mut seen_drops = BTreeSet::new();
    for removed in &removed_links {
        let Some(entry) = lock.skills.get(&removed.skill) else {
            continue;
        };
        for (def, root) in selected.iter().zip(roots.iter()) {
            let Some(root) = root else {
                continue;
            };
            if root.installed || root.physical != removed.physical_root {
                continue;
            }
            for reference in &entry.agents {
                if agent_reference_matches(reference, &def.id)
                    && seen_drops.insert((
                        removed.skill.clone(),
                        reference.clone(),
                        removed.physical_root.clone(),
                    ))
                {
                    drops.push(CleanDrop {
                        link: removed.path.clone(),
                        skill: removed.skill.clone(),
                        agent: def.id.clone(),
                        reference: reference.clone(),
                    });
                }
            }
        }
    }

    let mut seen_repairs = BTreeSet::new();
    for (def, root) in selected.iter().zip(roots.iter()) {
        let Some(root) = root else {
            continue;
        };
        if !root.installed || root.physical == store_id {
            continue;
        }
        for (name, entry) in &lock.skills {
            if !lock_entry_has_agent(entry, &def.id) {
                continue;
            }
            let canonical = store.join(name);
            let target_is_entity = fs::symlink_metadata(&canonical)
                .map(|meta| meta.is_dir() && !is_link_meta(&meta))
                .unwrap_or(false);
            if !target_is_entity {
                push_unresolved(
                    &mut unresolved,
                    &mut unresolved_seen,
                    "MISSING_ENTITY",
                    "Locked skill is missing from the Canonical Store",
                    name,
                    Some(&def.id),
                    Some(&canonical),
                );
                continue;
            }
            if !seen_repairs.insert((root.physical.clone(), name.clone())) {
                continue;
            }
            let link = root.path.join(name);
            match fs::symlink_metadata(&link) {
                Err(_) => actions.push(action(
                    "relink",
                    name,
                    Some(&def.id),
                    Some(&link),
                    Some(&canonical),
                    "create",
                )),
                Ok(meta) if is_link_meta(&meta) && points_to(&link, &canonical) => {}
                Ok(_) => push_unresolved(
                    &mut unresolved,
                    &mut unresolved_seen,
                    "TARGET_CONFLICT",
                    "A non-managed target blocks restoring the locked link",
                    name,
                    Some(&def.id),
                    Some(&link),
                ),
            }
        }
    }

    for drop in &drops {
        actions.push(action(
            "forget_agent",
            &drop.skill,
            Some(&drop.agent),
            Some(&lock_path),
            None,
            "remove_lock_reference",
        ));
    }
    let plan = make_plan(scope, actions);
    match approve(&a.confirm, plan.clone(), "skill clean")? {
        Gate::Dry(plan) => {
            return Ok(Output::planned_with(
                plan,
                json!({"applied": false, "unresolved": unresolved}),
            ))
        }
        Gate::Applied => {}
    }

    let mut removed_paths = Vec::new();
    let mut restored_paths = Vec::new();
    let mut failures = Vec::new();
    for act in &plan.actions {
        let Some(display_path) = act.path.as_deref() else {
            continue;
        };
        let path = PathBuf::from(display_path);
        match act.kind.as_str() {
            "unlink" => match remove_link(&path) {
                Ok(()) => removed_paths.push(path),
                Err(error) => failures.push(format!("{}: {}", path.display(), error.message)),
            },
            "relink" => {
                let Some(target) = act.target.as_deref() else {
                    continue;
                };
                match create_link(Path::new(target), &path) {
                    Ok(()) => restored_paths.push(path),
                    Err(error) => failures.push(format!("{}: {}", path.display(), error.message)),
                }
            }
            _ => {}
        }
    }

    let mut lock = lock;
    let removed_set: BTreeSet<PathBuf> = removed_paths.iter().cloned().collect();
    let mut lock_changed = false;
    let mut removed_references = Vec::new();
    for drop in &drops {
        if !removed_set.contains(&drop.link) {
            continue;
        }
        if let Some(entry) = lock.skills.get_mut(&drop.skill) {
            let before = entry.agents.len();
            entry
                .agents
                .retain(|reference| reference != &drop.reference);
            if entry.agents.len() != before {
                lock_changed = true;
                removed_references.push(json!({
                    "skill": drop.skill, "agent": drop.agent, "reference": drop.reference,
                }));
            }
        }
    }
    if lock_changed {
        if let Err(error) = write_lock(env, scope, &lock) {
            failures.push(format!("lock: {}", error.message));
        }
    }
    if !failures.is_empty() {
        for path in &restored_paths {
            if let Err(error) = remove_link(path) {
                failures.push(format!(
                    "could not roll back restored link {}: {}",
                    path.display(),
                    error.message
                ));
            }
        }
        return err("PARTIAL_FAILURE", failures.join("; "));
    }

    Ok(Output::new(json!({
        "applied": true,
        "plan_hash": plan.hash,
        "scope": scope,
        "actions": plan.actions,
        "removed_links": removed_paths.iter().map(|p| p.display().to_string()).collect::<Vec<_>>(),
        "restored_links": restored_paths.iter().map(|p| p.display().to_string()).collect::<Vec<_>>(),
        "removed_lock_references": removed_references,
        "unresolved": unresolved,
    })))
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
            let root = required_agent_root(env, &def, scope)?;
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
    let old = required_agent_root(env, &def, scope)?;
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
            Some(&def.id),
            Some(&old),
            None,
            "copy",
        ));
        actions.push(action(
            "move_root",
            "",
            Some(&def.id),
            Some(&old),
            Some(&target),
            "move",
        ));
    }
    actions.push(action(
        "redirect_root",
        "",
        Some(&def.id),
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
        for def in all_agents() {
            let Some(root) = env.agent_root(&def, s) else {
                continue;
            };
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
                AgentCommand::Add(a) => AgentCommand::Add(AgentAddArgs {
                    id: a.id.clone(),
                    name: a.name.clone(),
                    global_root: a.global_root.clone(),
                    project_root: a.project_root.clone(),
                    commands: a.commands.clone(),
                    configs: a.configs.clone(),
                }),
                AgentCommand::Remove(a) => {
                    AgentCommand::Remove(AgentRemoveArgs { id: a.id.clone() })
                }
            },
        ),
        Commands::Skill(c) => cmd_skills(
            &env,
            match c {
                SkillCommand::List(a) => SkillCommand::List(SkillListArgs {
                    agent: a.agent.clone(),
                    updatable: a.updatable,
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
                    all: a.all,
                    skip_existing: a.skip_existing,
                    excludes: a.excludes.clone(),
                    list: a.list,
                    subdir: a.subdir.clone(),
                    git_ref: a.git_ref.clone(),
                    scope: a.scope.clone(),
                    confirm: a.confirm.clone(),
                }),
                SkillCommand::Adopt(a) => SkillCommand::Adopt(AdoptArgs {
                    skill: a.skill.clone(),
                    from_agent: a.from_agent.clone(),
                    all: a.all,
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
                SkillCommand::Clean(a) => SkillCommand::Clean(CleanArgs {
                    agent: a.agent.clone(),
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
                AgentCommand::Add(_) => "add",
                AgentCommand::Remove(_) => "remove",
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
                SkillCommand::Clean(_) => "clean",
            }
        ),
        Commands::Sync(_) => "sync".into(),
        Commands::Doctor(_) => "doctor".into(),
    }
}
fn cell(v: &Value) -> String {
    match v {
        Value::Null => "-".into(),
        Value::String(s) => s.clone(),
        Value::Bool(b) => b.to_string(),
        other => other.to_string(),
    }
}
fn table(headers: &[&str], rows: Vec<Vec<String>>) {
    let mut widths: Vec<usize> = headers.iter().map(|h| h.len()).collect();
    for row in &rows {
        for (i, value) in row.iter().enumerate() {
            widths[i] = widths[i].max(value.chars().count());
        }
    }
    let border = widths
        .iter()
        .map(|w| format!("+{}", "-".repeat(w + 2)))
        .collect::<String>()
        + "+";
    let line = |cols: Vec<String>| -> String {
        widths
            .iter()
            .zip(cols)
            .map(|(w, c)| format!("| {:<width$}", c, width = *w))
            .collect::<String>()
            + " |"
    };
    println!("{border}");
    println!("{}", line(headers.iter().map(|x| x.to_string()).collect()));
    println!("{border}");
    for row in rows {
        println!("{}", line(row));
    }
    println!("{border}");
}
fn section(label: &str, value: &Value) {
    println!("{label}: {}", cell(value));
}
fn render_unresolved(result: &Value) {
    let unresolved = result["unresolved"].as_array().cloned().unwrap_or_default();
    if unresolved.is_empty() {
        return;
    }
    let rows = unresolved
        .into_iter()
        .map(|issue| {
            vec![
                cell(&issue["code"]),
                cell(&issue["agent"]),
                cell(&issue["skill"]),
                cell(&issue["message"]),
            ]
        })
        .collect();
    table(&["UNRESOLVED", "AGENT", "SKILL", "MESSAGE"], rows);
}
fn render_human(command: &str, response: &Value) {
    if response["ok"] != true {
        println!(
            "error[{}]: {}",
            cell(&response["error"]["code"]),
            cell(&response["error"]["message"])
        );
        return;
    }
    let result = &response["result"];
    if let Some(plan) = response.get("plan").filter(|p| !p.is_null()) {
        println!("Plan scope: {}", cell(&plan["scope"]));
        println!("Plan hash: {}", cell(&plan["hash"]));
        let plan_actions = plan["actions"].as_array().cloned().unwrap_or_default();
        let has_hashes = plan_actions
            .iter()
            .any(|a| a.get("old_sha256").is_some() || a.get("new_sha256").is_some());
        let rows = plan_actions
            .iter()
            .map(|a| {
                let mut row = vec![
                    cell(&a["kind"]),
                    cell(&a["skill"]),
                    cell(&a["agent"]),
                    cell(&a["status"]),
                    cell(&a["path"]),
                    cell(&a["target"]),
                ];
                if has_hashes {
                    row.push(cell(&a["old_sha256"]));
                    row.push(cell(&a["new_sha256"]));
                }
                row
            })
            .collect();
        if has_hashes {
            table(
                &[
                    "ACTION",
                    "SKILL",
                    "AGENT",
                    "STATUS",
                    "PATH",
                    "TARGET",
                    "OLD SHA256",
                    "NEW SHA256",
                ],
                rows,
            );
        } else {
            table(
                &["ACTION", "SKILL", "AGENT", "STATUS", "PATH", "TARGET"],
                rows,
            );
        }
        let skipped = plan["skipped"].as_array().cloned().unwrap_or_default();
        if !skipped.is_empty() {
            let rows = skipped
                .iter()
                .map(|a| vec![cell(&a["kind"]), cell(&a["skill"]), cell(&a["status"])])
                .collect();
            table(&["SKIPPED", "SKILL", "REASON"], rows);
        }
        render_unresolved(result);
        if plan_actions.is_empty() {
            println!("No changes required.");
        } else if response["result"]["applied"] != true {
            println!(
                "Dry run: no changes made. Re-run with --yes or --plan-hash {} to apply.",
                cell(&plan["hash"])
            );
        }
        return;
    }
    match command {
        "skill add" if result.get("available").is_some() => {
            let available = result["available"].as_array().cloned().unwrap_or_default();
            let rows = available
                .iter()
                .map(|skill| {
                    vec![
                        cell(&skill["name"]),
                        cell(&skill["path"]),
                        cell(&skill["description"]),
                    ]
                })
                .collect();
            table(&["NAME", "PATH", "DESCRIPTION"], rows);
            println!(
                "Available skills: {}",
                result["available"].as_array().map(|a| a.len()).unwrap_or(0)
            );
        }
        "agent list" => {
            let rows = result["agents"]
                .as_array()
                .cloned()
                .unwrap_or_default()
                .into_iter()
                .map(|a| {
                    vec![
                        cell(&a["id"]),
                        cell(&a["display_name"]),
                        cell(&a["detection_status"]),
                        cell(&a["command_found"]),
                        cell(&a["global_root"]),
                    ]
                })
                .collect();
            table(&["ID", "NAME", "STATUS", "PROGRAM", "GLOBAL ROOT"], rows);
            println!(
                "Supported agents: {}",
                result["agents"].as_array().map(|a| a.len()).unwrap_or(0)
            );
        }
        "agent scan" => {
            let rows = result["agents"]
                .as_array()
                .cloned()
                .unwrap_or_default()
                .into_iter()
                .map(|a| {
                    vec![
                        cell(&a["id"]),
                        cell(&a["scope"]),
                        cell(&a["detection_status"]),
                        cell(&a["command_found"]),
                        cell(&a["skills_count"]),
                        cell(&a["skills_root"]["path"]),
                    ]
                })
                .collect();
            table(
                &[
                    "AGENT",
                    "SCOPE",
                    "STATUS",
                    "PROGRAM",
                    "SKILLS",
                    "SKILLS ROOT",
                ],
                rows,
            );
            println!(
                "Detected agent scopes: {}",
                result["agents"].as_array().map(|a| a.len()).unwrap_or(0)
            );
        }
        "agent show" => {
            println!(
                "Agent: {} ({})",
                cell(&result["agent"]),
                cell(&result["display_name"])
            );
            let scopes = result["scopes"].as_array().cloned().unwrap_or_default();
            for s in &scopes {
                println!();
                println!("[{}]", cell(&s["scope"]));
                section("Name", &s["display_name"]);
                section("Status", &s["detection_status"]);
                section("Program", &s["command_path"]);
                section("Config found", &s["config_exists"]);
                section("Skills root", &s["skills_root"]["path"]);
                section("Link kind", &s["skills_root"]["link_kind"]);
                section("Link target", &s["skills_root"]["target"]);
                section("Skills count", &s["skills_count"]);
            }
            if scopes.is_empty() {
                println!();
                println!("No project-scope content in this directory.");
            }
        }
        "skill list" => {
            let items = result["skills"].as_array().cloned().unwrap_or_default();
            if items
                .first()
                .map(|x| x.get("repository").is_some())
                .unwrap_or(false)
            {
                let rows = items
                    .into_iter()
                    .map(|s| {
                        vec![
                            cell(&s["name"]),
                            cell(&s["scope"]),
                            cell(&s["repository"]),
                            cell(&s["current_commit"]),
                            cell(&s["latest_commit"]),
                        ]
                    })
                    .collect();
                table(&["SKILL", "SCOPE", "REPOSITORY", "CURRENT", "LATEST"], rows);
                println!("Checked {} Git-backed skill(s).", cell(&result["checked"]));
            } else {
                let rows = items
                    .into_iter()
                    .map(|s| {
                        vec![
                            cell(&s["name"]),
                            cell(&s["scope"]),
                            cell(&s["agent"]),
                            cell(&s["kind"]),
                            cell(&s["valid"]),
                            cell(&s["path"]),
                        ]
                    })
                    .collect();
                table(&["SKILL", "SCOPE", "AGENT", "KIND", "VALID", "PATH"], rows);
            }
        }
        "skill show" => {
            let rows = result["locations"]
                .as_array()
                .cloned()
                .unwrap_or_default()
                .into_iter()
                .map(|s| {
                    vec![
                        cell(&s["scope"]),
                        cell(&s["agent"]),
                        cell(&s["kind"]),
                        cell(&s["path"]),
                    ]
                })
                .collect();
            table(&["SCOPE", "AGENT", "KIND", "PATH"], rows);
        }
        "doctor" => {
            let issues = result["issues"].as_array().cloned().unwrap_or_default();
            if issues.is_empty() {
                println!("Healthy: no issues found.");
            } else {
                let rows = issues
                    .into_iter()
                    .map(|i| {
                        vec![
                            cell(&i["code"]),
                            cell(&i["scope"]),
                            cell(&i["skill"]),
                            cell(&i["path"]),
                        ]
                    })
                    .collect();
                table(&["ISSUE", "SCOPE", "SKILL", "PATH"], rows);
                println!("Found {} issue(s).", result["issue_count"]);
            }
        }
        _ => {
            if let Some(actions) = result["actions"].as_array() {
                let rows = actions
                    .iter()
                    .map(|a| {
                        vec![
                            cell(&a["kind"]),
                            cell(&a["skill"]),
                            cell(&a["agent"]),
                            cell(&a["status"]),
                        ]
                    })
                    .collect();
                table(&["ACTION", "SKILL", "AGENT", "STATUS"], rows);
            }
            if let Some(skipped) = result["skipped"].as_array() {
                if !skipped.is_empty() {
                    if skipped.iter().all(|item| item.is_string()) {
                        println!(
                            "Skipped existing: {}",
                            skipped.iter().map(cell).collect::<Vec<_>>().join(", ")
                        );
                    } else {
                        let rows = skipped
                            .iter()
                            .map(|item| {
                                vec![
                                    cell(&item["skill"]),
                                    cell(&item["code"]),
                                    cell(&item["message"]),
                                ]
                            })
                            .collect();
                        table(&["SKIPPED", "SKILL", "REASON"], rows);
                    }
                }
            }
            if let Some(adopted) = result["adopted"].as_array() {
                println!(
                    "Adopted skills: {}",
                    adopted.iter().map(cell).collect::<Vec<_>>().join(", ")
                );
            }
            if let Some(managed) = result["already_managed"].as_array() {
                println!(
                    "Already managed: {}",
                    managed.iter().map(cell).collect::<Vec<_>>().join(", ")
                );
            }
            if let Some(count) = result["ignored_count"].as_u64() {
                println!("Ignored non-skill entries: {count}");
            }
            if let Some(reason) = result["reason"].as_str() {
                println!("Reason: {reason}");
            }
            render_unresolved(result);
            if result.get("added") == Some(&json!(true)) {
                println!("Added custom agent: {}", cell(&result["agent"]));
            } else if result.get("removed") == Some(&json!(false)) {
                println!("Removed custom agent: {}", cell(&result["agent"]));
            } else if let Some(v) = result.get("agents").and_then(|v| v.as_array()) {
                println!(
                    "Applied to agents: {}",
                    v.iter().map(cell).collect::<Vec<_>>().join(", ")
                );
            }
            if result.get("removed") == Some(&json!(true)) {
                println!(
                    "Removed skills: {}",
                    result["removed"]
                        .as_array()
                        .map(|a| a.iter().map(cell).collect::<Vec<_>>().join(", "))
                        .unwrap_or_default()
                );
            }
            if let Some(v) = result.get("updated").and_then(|v| v.as_array()) {
                println!("Updated skills: {}", v.len());
            }
            if result["applied"] == true {
                println!("Applied successfully.");
            }
            if result["healthy"].is_boolean() {
                println!("Healthy: {}", result["healthy"]);
            }
        }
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
        render_human(&command, &response);
    }
    std::process::exit(code);
}
