# Skillzentrale

Skillzentrale is a Rust command-line tool for managing local agent skills and a DSH plugin that builds on it. It keeps one canonical copy of each shared skill and exposes it to agents through directory links instead of duplicating files in every agent directory.

Chinese: [README.md](README.md)

## What it does

- Read-only discovery of known agents, configuration locations, and skills roots on this machine. Command presence, configuration presence, skills-root presence, and unknown state are reported separately. `agent scan` shows only Installed Agents by default and adds other actually detected states with `--all`; `agent list` always shows the full Supported Agent catalog.
- User and project skill management: list the skills in an explicit source, install or batch-install, adopt, update, remove, clean managed links and lock references, restore, and diagnose.
- The canonical user store is `~/.agents/skills`; the project store is `<project>/.agents/skills`.
- `skill clean` reconciles only directory links managed by Skillzentrale and their lock references: it removes links and references that are no longer needed, restores locked links for installed Agents, and reports missing entities it cannot resolve. It never deletes canonical entities, unmanaged directories, or copies.
- The DSH plugin still exposes only `skillzentrale_query` and `skillzentrale_mutate`, with no independent management page. It provides read-only queries, plan-hash-confirmed mutations (including cleanup and batch install), a bilingual command interface, and a staged skill-creation workflow.
- **The CLI never creates skills or performs global search, discovery, or recommendations. `skill add --list` only lists skills in an explicitly given source.**

See [docs/SPEC-v0.3.md](docs/SPEC-v0.3.md) for the design specification.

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

`skillzentrale --version` must print `skillzentrale 0.3.5`.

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
skillzentrale agent scan --all
skillzentrale agent list
skillzentrale agent show dsh
skillzentrale agent show dsh --project
skillzentrale skill list
skillzentrale skill show example
skillzentrale doctor
```

Inspection never creates directories or links and does not read agent credentials. `agent scan` shows only Installed Agents by default, with human and JSON output agreeing; `--all` additionally shows other actually detected states such as `configuration_only` and `command_only`, but still omits Supported Agents with no evidence at all. `agent list` is unaffected by this filter.

Project-scope records appear only when the current working directory's project Skills Root exists and has at least one direct entry; broken links, invalid skills, and entries not managed by Skillzentrale count, while an empty directory does not. The same rule applies to `agent scan --all` and `agent show`. In a project with no such content, `agent show dsh --project` succeeds with `scopes: []` and the human output says `No project-scope content in this directory.` DSH plugin queries follow the same rule.

`doctor` reports broken links, duplicate entities, source drift, local modifications, and unmanaged directories.

### List and install skills

List the skills in a source first (read-only; writes no entities, links, or locks):

```sh
skillzentrale skill add ./skills --list
skillzentrale skill add owner/repo --list --json --exclude 'draft-*'
```

`--list` accepts only the source, `--subdir`, `--ref`, `--exclude`, and `--json` (also short form `-l`). It does not need or accept agents, scope, skill selection, confirmation flags, or `--skip-existing`. It returns an `available` array of `{name, description, path}`; human output is a `NAME`, `PATH`, `DESCRIPTION` table. Unlike upstream, `--list --json` is supported here. A source with no discoverable skills returns `SKILL_NOT_FOUND`.

The skill identifier is always the source skill directory's basename. The `SKILL.md` frontmatter `name` must be present and nonempty, but it is content and display metadata only: it may differ from the directory name or use Chinese, and it is not used for `--skill`/`--exclude` matching, safe-name validation, the installed directory name, or the lock key. The directory name itself must still use ASCII letters, digits, `-`, and `_`.

```sh
skillzentrale skill add ./path/to/skill --skill example --agent dsh --global --dry-run
skillzentrale skill add ./path/to/skill --skill example --agent dsh --global --yes

skillzentrale skill add https://github.com/owner/repo.git --skill example --agent claude-code --global --yes
skillzentrale skill add owner/repo --skill example --agent codex --project --yes

skillzentrale skill add ./skills --all --agent dsh --global --dry-run
skillzentrale skill add ./skills --all --exclude 'draft-*' --skip-existing --agent dsh --global --yes
skillzentrale skill add ./skills -s example -s other -a dsh -a codex -g -y
```

`-s/--skill` and `-a/--agent` can be repeated or given multiple values at once; `-g/--global`, `-p/--project`, and `-y/--yes` are short forms. Agents and scope are still required, and the plan is still shown and confirmed unless `--yes` is supplied. `--all` selects every discoverable skill in the source and is mutually exclusive with `--skill`. `--exclude` accepts exact names and `*`/`?` patterns, repeatable, space-separated, or comma-separated; patterns that match nothing are ignored. An explicitly selected `--skill` that is also excluded returns `SELECTION_CONFLICT`; excluding everything from `--all` or `--list` succeeds with an empty result. `--list` and `--all` fail the whole preflight on any invalid `SKILL.md` or duplicate skill name, listing or installing nothing.

`--skip-existing` works with `--all` or `--skill`. If a skill with the same name exists in the Canonical Store or any selected Agent root (including broken links, invalid skills, and unmanaged entries), the whole skill is skipped with no overwrite, no link, and no lock change, and the skipped item is reported. Without `--skip-existing`, `--all` overwrites same-name ordinary directories in the Canonical Store, including locally modified content; matching hashes are not rewritten. `--skill` still continues only when the name is absent or the hash matches, and conflicts on different content. Overwrites and link creation are transactional and roll back the work of this run on failure; a successful overwrite keeps no backup of the previous content, so review `old_sha256`, `new_sha256`, and skipped rows with `--dry-run` first. Symlink or Junction canonical entities, non-directory canonical paths, and existing unmanaged Agent targets (directories, files, or links) are still refused.

Remote sources are fetched in a temporary directory. Only skills selected with `--skill` or by `--all` are installed. Scripts in downloaded content are never executed. Before installation the tool checks path traversal, escaping symlinks, duplicate paths, unexpected file types, file count, and total size. The lock records the source, full commit SHA, and content hash.

Normal installation uses **per-skill directory links**: Junction on Windows and symlinks on Unix. Failure to create a link is an error; it never silently falls back to copying files into the agent directory. Name each target agent with `--agent`.

Batch installation and source listing take inspiration from `vercel-labs/skills` v1.13.1, but to protect the shared canonical store they deliberately **do not adopt** upstream's `--copy`, `--symlink`, or `--rename`, the `--all` behavior that selects every Agent and skips confirmation, or a copy fallback when link creation fails. Upstream has neither `--skip-existing` nor `--dry-run`.

### Adopt existing skills

Adopt one skill from an Agent's skills root:

```sh
skillzentrale skill adopt example --from-agent dsh --global --dry-run
skillzentrale skill adopt example --from-agent dsh --global --yes
```

Or adopt every eligible skill in that Agent's current scope:

```sh
skillzentrale skill adopt --from-agent dsh --all --global --dry-run
skillzentrale skill adopt --from-agent dsh --all --global --yes
```

`adopt` compares content hashes first:

- If the canonical store has no such name, the entity is moved there. Across volumes it is copied, fully verified, and only then removed from the source.
- If the canonical entity has the same hash, only the managed link is added.
- If the same name has different content, single-skill adoption stops with `CONFLICT`; with `--all`, that skill is reported under `skipped` and the other skills continue. Nothing is merged or overwritten.
- An already managed link is an idempotent no-op, while missing lock ownership is backfilled.
- A third-party link fails single adoption; with `--all` it is reported as `skipped`/`UNMANAGED_LINK` and is neither followed nor deleted.

`--all` is mutually exclusive with a single `<skill>`, operates on one Agent at a time, and still requires an explicit scope. It scans only direct children of the skills root: hidden entries, regular files, and directories without `SKILL.md` are ignored and counted in `ignored_count`; entries with `SKILL.md` but invalid metadata or an unsafe directory name are reported as `skipped`. A root equal to the Canonical Store returns a successful no-op with `root_is_canonical_store`; a missing root is an error.

Every actual migration, link creation, or lock update is part of one confirmation plan and transaction. An apply failure rolls back changes from this batch and reports `PARTIAL_FAILURE`; old copies that cannot be restored are retained and reported by path. Successful output lists `adopted`, `already_managed`, and `skipped` with reasons, plus `ignored_count`; conflicts skipped this way are not execution failures. Both single and batch adoption record or backfill lock ownership: new entries use the local canonical entity's absolute path as their source with null `commit`, `git_ref`, and `skill_path`; existing entries retain their source metadata and only gain the Agent and current hash. Skipped skills do not change the lock.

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

### Clean managed links and lock references

```sh
skillzentrale skill clean --global --dry-run
skillzentrale skill clean --global --yes
skillzentrale skill clean --project --agent dsh --dry-run --json
```

`skill clean` reconciles only directory links created by Skillzentrale and their lock references. It requires `--global` or `--project`; `--agent <id>` limits the check, relinking, and lock-reference removal to one Agent. The `-g`, `-p`, and `-y` short forms and `--dry-run`, `--yes`, `--plan-hash`, and `--json` work as for other mutations. It never deletes canonical entities, unmanaged directories, skill copies, or unmanaged Agent entries, and it performs no adoption or purge.

Cleanup eligibility depends only on whether an Agent's executable is found. Configuration, Skills Root residue, or project content is not installation evidence; leftovers from the legacy `vercel-labs/skills --all` do not make an Agent installed for cleanup. Lock ownership proves that a link is managed: the Agent being checked must appear in the skill lock entry's `agents`. A user-created link without a lock association is preserved even when it targets a canonical entity. The rules are:

- For an uninstalled Agent (no executable found), if the managed link's physical root is not used by any installed Agent, remove the link and delete the selected Agent's reference to that skill from the lock; unselected Agents keep their lock references unchanged.
- If the physical root is still used by an installed Agent: keep the link and lock references, even when the Agent being cleaned is uninstalled.
- For an installed Agent, restore a missing managed link recorded in the lock when the canonical entity exists. This is offline, does not mutate the lock, and does not push other central skills to that Agent.
- Managed broken links that point to a missing canonical entity are removed, and `MISSING_ENTITY` is reported under `unresolved` regardless of the Agent's install state. If an installed Agent's lock still references the missing entity, its lock reference is additionally retained; the command still exits 0 and reports the unresolved item instead of pretending cleanup is complete. A restore location blocked by an unmanaged target is also reported under `unresolved` (`TARGET_CONFLICT`).
- When a physical root equals the Canonical Store, it is never treated as a link to remove.

Result fields for applied actions include `actions`, `removed_links`, `restored_links`, `removed_lock_references`, and `unresolved`; `--dry-run` shows only the plan and unresolved items. Before running it, make sure `PATH` can find Agent programs still using a root; otherwise those Agents are treated as uninstalled. If an existing Agent root or entry cannot be read, the command fails with `PARTIAL_FAILURE` instead of treating an unknown state as cleaned.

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
- Some mutations return `unresolved` items (for example, missing-entity references retained by `skill clean`); the command may still exit 0. Check the JSON result and warnings in addition to the exit code.

## Install the DSH plugin

The plugin lives in `plugin/`. In DSH, open **Plugins**, choose to add a local plugin, and select that directory. Alternatively, download and extract the plugin ZIP from a GitHub Release and select the extracted directory. Installing a third-party plugin executes its Host code, so review it and approve explicitly.

Where `plugin_manager` is available, the official local installation call is:

```text
plugin_manager(action="install_bundle", target="<absolute-path>/skillzentrale/plugin")
```

Then inspect the plugin title, localized descriptions, icon, and diagnostics, and confirm the DSH version requirement. There are no Node.js dependencies to install or build step for the plugin. Make sure the CLI is on `PATH` before use.

This plugin version is `0.3.5` and requires the `skillzentrale` 0.3.5 CLI for queries, batch install, batch adopt, and cleanup.

### Plugin behavior

- The plugin exposes only the two tools `skillzentrale_query` and `skillzentrale_mutate`; there is no independent management page.
- Query agent and skill status on this machine. `agent.scan` accepts `all`; `skill.available` lists skills in a source read-only (via `skill add --list`) with `source`, `subdir`, `gitRef`, and `exclude`. It accesses a local or network source but is not a mutation. Queries forward scope to actions that support it; project queries follow the calling Agent's current working directory and the same "show only when the project root has a direct entry" rule as the CLI.
- Build mutation plans, then require confirmation tied to the exact plan; one confirmation cannot authorize different arguments. The available operations now include `skill.clean`; `skill.add` accepts `all`, `skills`, `skipExisting`, `exclude`, `subdir`, and `gitRef`, where `all` and `skills` are mutually exclusive and `agents` plus explicit scope remain required. `skill.clean` requires scope and accepts optional `agent`.
- Create a skill-authoring session through DSH. The Host owns state, permission boundaries, and session creation; a thin Client module owns localized command menus, notices, and results.
- User-facing plugin text supports Chinese and English and follows the active DSH language immediately, with English fallback. CLI text stays English.
- Agent tools do not expose `--yes`, redirect, or purge. Those remain explicit CLI operations for the user; cleanup reconciles only managed links and never deletes entities or unmanaged content.
- The CLI is launched with an argument array, not shell interpolation, and project operations use the calling Agent's cwd.

### Create a skill through DSH

There is no CLI creation command. The DSH flow deliberately keeps human confirmation at each stage instead of queuing skills on the user's behalf:

1. In an existing session, call `/skillzentrale-create` (no arguments; Create Skill is an argument-free action). The plugin resolves the latest commit of `mattpocock/skills`, downloads and verifies `grill-with-docs`, `implement`, `writing-for-agents`, and their required references, then creates a new session inheriting the current Workspace and preset. The receipt returns the Session ID and three pinned commits. Queue acceptance is not completion and the new session is not focused automatically. Use `/skillzentrale-create-cached` when explicitly reusing a verified cached commit.
2. Open the new session from the Sessions list and personally send `/grill-with-docs <requirements>`. Only the user-invocable face of `grill-with-docs` is initially available.
3. After the requirements interview is complete and the design is reviewed, personally send `/implement <confirmed scope>`. `implement` becomes available only after a normally completed grill turn; cancellation or error does not advance.
4. Only after the real `/implement` gesture is observed does the model-invocable face of `writing-for-agents` become available. The agent uses it to author and check the skill documentation before implementation, validation, and review.

All three skills are pinned to the same resolved full commit in an immutable cache. Partial downloads never overwrite a cached revision. On network failure, old cached content is never presented as the latest version; reusing it requires a separate user confirmation. Scripts from downloaded content are never executed, and upstream invocation flags are not rewritten.

## Security boundaries and limitations

- Skillzentrale is not a marketplace. It has no cross-source skill search, recommendations, telemetry, or remote safety score.
- Discovery checks known locations, relevant environment variables, and `PATH`; it never scans whole disks. A configuration trace does not prove an executable installation.
- Windows has no directory hard links, so Skillzentrale uses Junctions. Junctions target directories on local volumes only, not mapped network drives. Windows directory symlinks may also require Developer Mode or privileges.
- Whole-root replacement happens only through explicit `agent redirect`, never as an automatic install fallback.
- Uninstall removes managed links only; canonical entities require explicit `--purge`.
- `skill clean` reconciles only managed links and lock references; cleanup eligibility depends only on the executable, and configuration, Skills Root, or project residue is not installation evidence. It never deletes canonical entities, unmanaged directories, or copies, and performs no adoption or purge.
- `skill add --all` overwrites only same-name ordinary directories in the Canonical Store; symlink/Junction entities and unmanaged Agent targets still conflict. Failed overwrites roll back, and a successful overwrite keeps no old-content backup. `--skip-existing` skips the whole skill when a same-name item exists in the Canonical Store or any target Agent root, including broken or unmanaged entries.
- Skill creation needs GitHub access and the skill catalog/session APIs of the running DSH version. Failure to resolve the latest commit is not reported as success.
- Development and automated tests use isolated fixtures and do not migrate real agents. A platform is not reported as manually verified unless it was actually run.
- Registration of staged skills after session creation has a short race window. Before making a skill available, the implementation must verify the actual winning catalog entry for that name; it must fail closed instead of letting the user's slash command become ordinary text.

## Troubleshooting

- **`skillzentrale` not found**: run `cargo install --path .` and reopen the terminal, or add the release binary directory to `PATH`.
- **Windows link creation fails**: verify the target is a local-volume directory and check permissions. Do not hide the error by copying files manually; run `doctor`, then retry the explicit redirect or install.
- **An Agent is missing from `scan`**: only Installed Agents are listed by default; use `agent scan --all` for configuration-only or command-only records and compare with the full catalog from `agent list`. Project-scope status requires at least one direct entry in the current directory's project Skills Root; an empty result from `agent show <id> --project` is not an error.
- **Same-name conflict**: ordinary `--skill` stops on different content, while `--all` overwrites same-name ordinary directories in the Canonical Store unless `--skip-existing` is used. Inspect both hashes and paths and use `--dry-run --json`; symlink/Junction entities and unmanaged Agent targets are never overwritten, and no automatic merge occurs.
- **`skill add` reports `Unmanaged target already exists`**: the Agent root contains an ordinary copy or third-party link. Adopt one skill with `skill adopt <skill> --from-agent <agent> --global|--project --yes`, or every eligible skill with `skill adopt --from-agent <agent> --all --global|--project --yes`, then retry the install; do not delete the target or bypass the conflict manually.
- **`skill add --all` overwrote local modifications**: that is the explicit semantics without `--skip-existing`. Inspect `old_sha256`/`new_sha256` with `--dry-run --json` first, and add `--skip-existing` or use `--skill` when the local content must be kept.
- **`--list` rejects agents, scope, or `--skip-existing`**: it accepts only the source, `--subdir`, `--ref`, `--exclude`, and `--json`. Using `--all` with `--skill`, or naming an explicitly selected `--skill` in `--exclude`, returns `SELECTION_CONFLICT`.
- **`--skip-existing` skipped a skill**: a same-name item exists in the Canonical Store or a target Agent root (including broken, invalid, or unmanaged entries), so the whole skill is skipped; inspect and resolve that path first.
- **`skill clean` removed a still-needed link**: cleanup eligibility checks only whether the executable is found on `PATH`; confirm Agent program discovery and `agent scan` output in the correct environment first. Configuration, Skills Root, or project residue does not prevent cleanup.
- **`skill clean` reports `MISSING_ENTITY` but exits 0**: the missing entity is reported as an `unresolved` warning and the installed Agent's lock reference is retained; clean does not delete or recreate entities, so recovery is left to other flows.
- **Update refuses because of local modifications**: review and preserve those changes first. The tool never overwrites them silently.
- **Plugin is missing**: check the DSH version, bundle installation result, diagnostics on the Plugins page, and that the selected local path is an absolute plugin directory.
- **Plugin `skill.available` needs source access**: it is read-only, but a local directory or Git source may still require network access; it is not a mutation. `skill.clean` still requires `plan` first and `apply` by hash; the plugin never exposes `--yes`.
- **Plugin menu does not change language**: check the active DSH language setting. Metadata follows DSH locale resources and the command menu subscribes to the Client locale service. Unknown languages fall back to English.
- **Skill creation reports a network or commit error**: read the error code, confirm GitHub access, and never bypass hash or TLS checks. Offline reuse of a cached commit needs explicit consent.
- **Session creation succeeds but no skill is available**: use the returned Session ID and failure stage. Do not blindly repeat `/skillzentrale-create`; inspect the session skill catalog and diagnostics first.
- **Custom agent paths**: add a definition with `skillzentrale agent add my-agent --name "My Agent" --global-root .my-agent/skills --command my-agent`. `agent remove my-agent` refuses while managed links remain.

## Uninstall

1. Disable and remove the Skillzentrale plugin in DSH Plugins.
2. Run `cargo uninstall skillzentrale` and remove any manually copied binary from `PATH`.
3. Remove managed links with `skillzentrale skill remove ... --global --yes` as appropriate. Older tools may have left orphan managed links behind; run `skillzentrale skill clean --global --dry-run` first to inspect their cleanup plan. Use `--purge` separately only when the canonical entity is no longer needed.
4. Cached creation skills and redirect backups under `~/.skillzentrale/` are not removed automatically. Inspect and delete them explicitly. Do not delete a target still used by an agent link.

Design, vocabulary, and decisions: [docs/SPEC-v0.3.md](docs/SPEC-v0.3.md), [GLOSSARY.md](GLOSSARY.md), and [docs/adr/](docs/adr/).

## Development and verification

```sh
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-targets --all-features
node scripts/validate-plugin.mjs
node --test plugin/test/client.test.js plugin/test/host.test.js plugin/test/plan.test.js plugin/test/state.test.js plugin/test/upstream.test.js
```

CI runs these checks on Windows, Ubuntu, and macOS. Release builds run for tags matching `v*` or by manual dispatch and build six native targets plus a platform-independent plugin ZIP with `SHA256SUMS`. Test boundaries are documented in [docs/SEAMS.md](docs/SEAMS.md).
