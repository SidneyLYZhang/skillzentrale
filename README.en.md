# Skillzentrale

Skillzentrale is a Rust command-line tool for managing local agent skills and a DSH plugin that builds on it. It keeps one canonical copy of each shared skill and exposes it to agents through directory links instead of duplicating files in every agent directory.

Chinese: [README.md](README.md)

## What it does

- Read-only discovery of known agents, configuration locations, and skills roots on this machine. Command presence, configuration presence, skills-root presence, and unknown state are reported separately.
- User and project skill management: install, adopt, update, remove, restore, and diagnose.
- The canonical user store is `~/.agents/skills`; the project store is `<project>/.agents/skills`.
- The DSH plugin exposes query tools, plan-hash-confirmed mutation tools, a bilingual command interface, and a staged skill-creation workflow.
- **The CLI never creates, searches, discovers, or recommends skills.**

See [docs/SPEC.md](docs/SPEC.md) for the design specification.

## Full manual

[Chinese Wiki](docs/wiki/zh/installation.md) · [English Wiki](docs/wiki/en/installation.md). Installation starts from Release downloads; the CLI reference, plugin installation, quickstart, guide and troubleshooting pages are available in both languages.

## Requirements

- Rust and Cargo. This repository is developed and locally checked with Rust `1.101.0`; use a current stable toolchain.
- Git on `PATH` for Git-backed sources other than local directories.
- Node.js 22 or later for plugin validation and tests only. Running the compiled CLI does not require Node.js.
- DSH `0.4.0-rc.1` for the bundled plugin. Its manifest declares `engines.dsh: ^0.4.0-rc.1`; check compatibility before installing on another DSH release.
- A standard native build toolchain on macOS and Linux as required by Rust.

## Install

### Build from source

```sh
git clone https://github.com/SidneyLYZhang/skillzentrale.git
cd skillzentrale
cargo build --release
cargo test --all-targets
```

The binary is `target/release/skillzentrale.exe` on Windows and `target/release/skillzentrale` on Unix:

```sh
./target/release/skillzentrale --help
```

PowerShell:

```powershell
.\target\release\skillzentrale.exe --help
```

### Put it on PATH

```sh
cargo install --path .
skillzentrale --version
```

The DSH plugin invokes `skillzentrale` directly with an argument array, never through a shell. It searches `PATH` by default. If you did not use `cargo install`, add `target/release` to `PATH` or set `binaryPath` in the plugin row's configuration.

### Prebuilt releases

GitHub Releases provide platform archives and `SHA256SUMS`. Verify the checksum, extract the archive, and place `skillzentrale` (or `skillzentrale.exe`) in a directory on `PATH`. Supported targets are listed by `.github/workflows/release.yml`; local development verification has run on Windows only, while GitHub Actions is configured for Windows, Ubuntu, and macOS.

## Storage model

| Object | Default | Notes |
| --- | --- | --- |
| User canonical skill | `~/.agents/skills/<skill>/` | Reuses the existing shared store; no second entity library |
| Project canonical skill | `<project>/.agents/skills/<skill>/` | Owned by the project and optionally committed |
| Global state | `~/.skillzentrale/` | Created lazily on first write; configuration, global lock, immutable creation-skill cache, and redirect backups appear only when needed |
| Project lock | `<project>/skillzentrale-lock.json` | Records project source, pinned commit, and content hash; may be version-controlled |
| Temporary downloads and staging | System temporary directory | Cleaned after installation or failure |
| Agent skills roots | Known directories per agent | Receive managed directory links; canonical files stay in the shared store |

User and project are visibility scopes. Every mutation explicitly selects `--global` or `--project`; reads summarize both scopes by default.

## Usage

CLI help, prose output, and JSON field names are English. Every command supports `--json`. Run `skillzentrale <command> --help` for the exact accepted syntax.

### Read-only inspection

```sh
skillzentrale agent scan
skillzentrale agent list
skillzentrale agent show dsh
skillzentrale skill list
skillzentrale skill show example
skillzentrale doctor
```

Inspection never creates directories or links and does not read agent credentials. `doctor` reports broken links, duplicate entities, source drift, local modifications, and unmanaged directories.

### Install a skill

```sh
skillzentrale skill add ./path/to/skill --skill example --agent dsh --global --dry-run
skillzentrale skill add ./path/to/skill --skill example --agent dsh --global --yes

skillzentrale skill add https://github.com/owner/repo.git --skill example --agent claude-code --global --yes
skillzentrale skill add owner/repo --skill example --agent codex --project --yes
```

Remote sources are fetched in a temporary directory. Only skills explicitly selected with `--skill` are installed. Scripts in downloaded content are never executed. Before installation the tool checks path traversal, escaping symlinks, duplicate paths, unexpected file types, file count, and total size. The lock records the source, full commit SHA, and content hash.

Normal installation uses **per-skill directory links**: Junction on Windows and symlinks on Unix. Failure to create a link is an error; it never silently falls back to copying files into the agent directory. Name each target agent with `--agent`.

### Adopt an existing skill

```sh
skillzentrale skill adopt example --from-agent dsh --global --dry-run
skillzentrale skill adopt example --from-agent dsh --global --yes
```

`adopt` compares content hashes first:

- If the canonical store has no such name, the entity is moved there. Across volumes it is copied, fully verified, and only then removed from the source.
- If the canonical entity has the same hash, only the managed link is added.
- If the same name has different content, adoption stops with a conflict; nothing is merged or overwritten.

Unselected directories and links are untouched. External links are reported, not automatically removed or rewritten.

### Update

```sh
skillzentrale skill update example --global --yes
```

Use `--dry-run` first. The plan lists every affected link and agent: a user-level canonical entity is shared, so updating it changes what other readers see. Locally modified content stops the update rather than being overwritten silently.

### Remove or purge

```sh
skillzentrale skill remove example --agent dsh --global --yes
skillzentrale skill remove example --agent dsh --global --purge --yes
```

Removal defaults to deleting only the selected agent's managed link. `--purge` is a separate entity deletion, available only as a direct user CLI operation and not exposed as an agent tool. Confirm that no other managed link depends on the entity before purging it.

### Redirect an agent skills root

```sh
skillzentrale agent redirect dsh D:/shared/dsh-skills --global --dry-run
skillzentrale agent redirect dsh D:/shared/dsh-skills --global --yes
```

This changes the agent's whole skills root, not one skill. It preflights the target, preserves a backup of the previous directory, and verifies the resulting link. Backups are retained until the user explicitly cleans them up. Redirects are not exposed through DSH agent tools.

### Restore from the lock

```sh
skillzentrale sync --global
skillzentrale sync --project
```

`sync` restores pinned commits and files from the global lock or the project's `skillzentrale-lock.json`. A project lock can travel with the repository and restore the same sources and commits on another machine. Restore follows the same path-safety, hash-check, and local-modification rules.

## Plans, confirmation, and JSON

Every mutation builds a plan first:

```sh
skillzentrale skill remove example --agent dsh --global --dry-run --json
```

- An interactive terminal asks for confirmation; cancelling leaves disk untouched.
- Non-interactive execution requires `--yes`; without it, the command stops safely.
- `--json` returns machine-readable results with stable error codes. Use exit status and JSON status, not prose parsing, for automation.
- Conflicts fail instead of silently merging, retrying, or overwriting.

## Install the DSH plugin

The plugin lives in `plugin/`. In DSH, open **Plugins**, choose to add a local plugin, and select that directory. Alternatively, download and extract the plugin ZIP from a GitHub Release and select the extracted directory. Installing a third-party plugin executes its Host code, so review it and approve explicitly.

Where `plugin_manager` is available, the official local installation call is:

```text
plugin_manager(action="install_bundle", target="<absolute-path>/skillzentrale/plugin")
```

Then inspect the plugin title, localized descriptions, icon, and diagnostics, and confirm the DSH version requirement. There are no Node.js dependencies to install or build step for the plugin. Make sure the CLI is on `PATH` before use.

### Plugin behavior

- Query agent and skill status on this machine.
- Build mutation plans, then require confirmation tied to the exact plan; one confirmation cannot authorize different arguments.
- Create a skill-authoring session through DSH. The Host owns state, permission boundaries, and session creation; a thin Client module owns localized command menus, notices, and results.
- User-facing plugin text supports Chinese and English and follows the active DSH language immediately, with English fallback. CLI text stays English.
- Agent tools do not expose redirect or purge. Those remain explicit CLI operations for the user.
- The CLI is launched with an argument array, not shell interpolation.

### Create a skill through DSH

There is no CLI creation command. The DSH flow deliberately keeps human confirmation at each stage instead of queuing skills on the user's behalf:

1. In an existing session, call `/skillzentrale-create` (no arguments; Create Skill is an argument-free action). The plugin resolves the latest commit of `mattpocock/skills`, downloads and verifies `grill-with-docs`, `implement`, `writing-for-agents`, and their required references, then creates a new session inheriting the current Workspace and preset. The receipt returns the Session ID and three pinned commits. Queue acceptance is not completion and the new session is not focused automatically. Use `/skillzentrale-create-cached` when explicitly reusing a verified cached commit.
2. Open the new session from the Sessions list and personally send `/grill-with-docs <requirements>`. Only the user-invocable face of `grill-with-docs` is initially available.
3. After the requirements interview is complete and the design is reviewed, personally send `/implement <confirmed scope>`. `implement` becomes available only after a normally completed grill turn; cancellation or error does not advance.
4. Only after the real `/implement` gesture is observed does the model-invocable face of `writing-for-agents` become available. The agent uses it to author and check the skill documentation before implementation, validation, and review.

All three skills are pinned to the same resolved full commit in an immutable cache. Partial downloads never overwrite a cached revision. On network failure, old cached content is never presented as the latest version; reusing it requires a separate user confirmation. Scripts from downloaded content are never executed, and upstream invocation flags are not rewritten.

## Security boundaries and limitations

- Skillzentrale is not a marketplace. It has no search discovery, recommendations, telemetry, or remote safety score.
- Discovery checks known locations, relevant environment variables, and `PATH`; it never scans whole disks. A configuration trace does not prove an executable installation.
- Windows has no directory hard links, so Skillzentrale uses Junctions. Junctions target directories on local volumes only, not mapped network drives. Windows directory symlinks may also require Developer Mode or privileges.
- Whole-root replacement happens only through explicit `agent redirect`, never as an automatic install fallback.
- Uninstall removes managed links only; canonical entities require explicit `--purge`.
- Skill creation needs GitHub access and the skill catalog/session APIs of the running DSH version. Failure to resolve the latest commit is not reported as success.
- Development and automated tests use isolated fixtures and do not migrate real agents. A platform is not reported as manually verified unless it was actually run.
- Registration of staged skills after session creation has a short race window. Before making a skill available, the implementation must verify the actual winning catalog entry for that name; it must fail closed instead of letting the user's slash command become ordinary text.

## Troubleshooting

- **`skillzentrale` not found**: run `cargo install --path .` and reopen the terminal, or add the release binary directory to `PATH`.
- **Windows link creation fails**: verify the target is a local-volume directory and check permissions. Do not hide the error by copying files manually; run `doctor`, then retry the explicit redirect or install.
- **Same-name conflict**: inspect both content hashes and paths and decide which entity to keep. The tool does not merge automatically. Use `--dry-run --json` to inspect the plan.
- **Update refuses because of local modifications**: review and preserve those changes first. The tool never overwrites them silently.
- **Plugin is missing**: check the DSH version, bundle installation result, diagnostics on the Plugins page, and that the selected local path is an absolute plugin directory.
- **Plugin menu does not change language**: check the active DSH language setting. Metadata follows DSH locale resources and the command menu subscribes to the Client locale service. Unknown languages fall back to English.
- **Skill creation reports a network or commit error**: read the error code, confirm GitHub access, and never bypass hash or TLS checks. Offline reuse of a cached commit needs explicit consent.
- **Session creation succeeds but no skill is available**: use the returned Session ID and failure stage. Do not blindly repeat `/skillzentrale-create`; inspect the session skill catalog and diagnostics first.
- **Custom agent paths**: add a definition with `skillzentrale agent add my-agent --name "My Agent" --global-root .my-agent/skills --command my-agent`. `agent remove my-agent` refuses while managed links remain.

## Uninstall

1. Disable and remove the Skillzentrale plugin in DSH Plugins.
2. Run `cargo uninstall skillzentrale` and remove any manually copied binary from `PATH`.
3. Remove managed links with `skillzentrale skill remove ... --global --yes` as appropriate. Use `--purge` separately only when the canonical entity is no longer needed.
4. Cached creation skills and redirect backups under `~/.skillzentrale/` are not removed automatically. Inspect and delete them explicitly. Do not delete a target still used by an agent link.

Design, vocabulary, and decisions: [docs/SPEC.md](docs/SPEC.md), [GLOSSARY.md](GLOSSARY.md), and [docs/adr/](docs/adr/).

## Development and verification

```sh
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-targets --all-features
node scripts/validate-plugin.mjs
node --test plugin/test/client.test.js plugin/test/host.test.js plugin/test/plan.test.js plugin/test/state.test.js plugin/test/upstream.test.js
```

CI runs these checks on Windows, Ubuntu, and macOS. Release builds run for tags matching `v*` or by manual dispatch and build six native targets plus a platform-independent plugin ZIP with `SHA256SUMS`. Test boundaries are documented in [docs/SEAMS.md](docs/SEAMS.md).
