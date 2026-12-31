# skillzentrale manual

## NAME

`skillzentrale` — manage local Agent skills, shared entities and directory links.

## SYNOPSIS

```text
skillzentrale [--json] <COMMAND> [OPTIONS]
skillzentrale agent scan|list|show|add|remove|redirect ...
skillzentrale skill list|show|add|adopt|update|remove|clean ...
skillzentrale sync --global|--project [--yes|--plan-hash HASH]
skillzentrale doctor [--global|--project]
```

## DESCRIPTION

`--json` preserves the stable machine interface. Default human output uses English ASCII tables and labelled summaries. Mutations first produce a plan: confirm in an interactive terminal or supply `--yes`; `--plan-hash` binds execution to a reviewed plan. Mutations require `--global` or `--project`; reads default to both. The CLI does not create skills or perform global search or recommendations; `skill add --list` only lists skills in an explicit source.

## OPTIONS

`--json` emits one JSON document. `--dry-run` prints a plan without changes. `--yes` (short form `-y`) approves execution. `--plan-hash <sha256>` requires that exact plan. `-h, --help` shows help and `-V, --version` prints the version. `--global` and `--project` are mutually exclusive (short forms `-g` and `-p`). `--exclude`, `--skip-existing`, and `--list` are specific to `skill add`; `--all` applies to `agent scan` and `skill add`.

## COMMANDS

- `agent list`: full Supported Agent catalog, including the current Vercel set, DSH and custom definitions; columns show ID, name, status, program and global root. Project-only adapters show no global root. The catalog is unaffected by `agent scan` filtering.
- `agent scan [--all]`: default and JSON output list only records whose `detection_status` is `installed`, with Scope, program, detection status, skill count and roots. `--all` additionally lists other actually detected states such as `configuration_only` and `command_only`, but never Supported Agents with no evidence at all. Project-scope records appear only when the current working directory's project Skills Root exists and has at least one direct entry; broken links, invalid skill directories and unmanaged entries count, while an empty directory does not. `--all` does not bypass this rule.
- `agent show <id>`: shows labelled global/project sections by default; narrow with `--global` or `--project`. The project section follows the same rule: the current directory's project Skills Root must exist with a direct entry. With explicit `--project` and no such content the command still succeeds with `scopes: []`, and human output says `No project-scope content in this directory.` Aliases work; an unknown ID fails.
- `agent add <id> --name NAME --global-root PATH [--project-root PATH] [--command NAME]... [--config PATH]...`: persists a custom adapter. `agent remove <id>` refuses while managed links remain.
- `agent redirect <agent> <target>`: user-only CLI root relocation with preflight, backup and verification.
- `skill list [--agent ID] [--updatable]`: lists Scope, Skill, Agent, Kind, Valid and Path. `--updatable` accesses the network and lists only Git-managed skills whose local hash matches the lock and whose selected upstream content hash differs, showing Skill, Scope, Repository, Current and Latest. Failures exit non-zero.
- `skill show <skill>`: shows canonical entity and link positions by scope/agent.
- `skill add <source> [--skill NAME...|--all] --agent ID... [--skip-existing] [--exclude PATTERN...] [--subdir PATH] [--ref REF] [--global|--project] [--dry-run|--yes|--plan-hash SHA256]`: installs skills from a local or Git source and creates links. `-s/--skill` and `-a/--agent` may be repeated or take multiple values at once; `--all` selects every discoverable skill in the source and is mutually exclusive with `--skill`. Agents and scope remain required, and confirmation is unchanged. Without `--skip-existing`, `--all` overwrites same-name ordinary directories in the Canonical Store (including local modifications; matching hashes are not rewritten), rolls back transactionally on failure, and keeps no old-content backup after success; ordinary `--skill` still conflicts on different content. Symlink/Junction entities, non-directory canonical paths and unmanaged Agent targets are refused. `--skip-existing` works with `--all` or `--skill` and skips the whole skill when a same-name item exists in the Canonical Store or any target Agent root (including broken, invalid or unmanaged entries), with no overwrite, added link or lock change. Path, link, type, size and count checks apply.
- `skill add <source> --list [--subdir PATH] [--ref REF] [--exclude PATTERN...] [--json]`: lists available skills in the source read-only and writes no entities, links or locks. It accepts only the source, `--subdir`, `--ref`, `--exclude`, and `--json` (short form `-l`), and rejects agents, scope, skill selection, confirmation flags and `--skip-existing`. It returns an `available` array whose entries contain `name`, `description`, and `path`; human output is a `NAME`/`PATH`/`DESCRIPTION` table. `--exclude` accepts exact names and `*`/`?` patterns, repeatable, space-separated or comma-separated; nonmatching patterns are ignored. An explicitly selected `--skill` that is excluded returns `SELECTION_CONFLICT`; excluding everything yields an empty successful list. A source with no discoverable skills returns `SKILL_NOT_FOUND`. `--list` and `--all` fail the whole preflight on any invalid `SKILL.md` or duplicate skill name.
- Naming: the installed skill identifier is the source directory basename. The frontmatter `name` must exist and be nonempty, but it may differ from the directory name or use Chinese and is not used for `--skill`/`--exclude` matching, safe-name validation, the installed directory, or the lock key. Source directory names remain limited to ASCII letters, digits, `-`, and `_`; duplicate detection uses the directory basename.
- `skill adopt <skill> --from-agent ID` / `skill adopt --all --from-agent ID`: adopts existing skills from an Agent root into the Canonical Store and records lock ownership. Single-skill adoption requires `<skill>` and is mutually exclusive with `--all`; `--all` processes only direct children of that Agent's root for the explicit scope. A missing target, third-party link, or conflicting content fails single adoption. With `--all`, already managed links are idempotent and backfill ownership, same-hash canonical entities receive only a link, and different content, invalid `SKILL.md`/unsafe names, and third-party links are reported under `skipped` while other skills continue; hidden entries, regular files, and directories without `SKILL.md` count toward `ignored_count`. A root equal to the Canonical Store is a successful no-op (`root_is_canonical_store`); a missing root returns `AGENT_ROOT_NOT_FOUND`. The plan includes migration/copy, links, lock updates, and skipped items; an apply failure rolls back this batch, and successful output contains `adopted`, `already_managed`, `skipped` with reasons, and `ignored_count`. Both single and batch adoption ensure lock ownership: new entries use the absolute canonical path as `source` without fabricated Git metadata; existing entries retain source metadata and update only the current Agent and necessary hash; skipped conflicts do not change the lock.
- `skill update [skill] --global|--project`: advances locked Git sources and lists every affected reader; local edits and unchanged skills are protected.
- `skill remove <skill> --agent ID`: removes a managed link. `--purge` is user-only CLI deletion and refuses while references remain.
- `skill clean [--agent ID] --global|--project [--dry-run|--yes|--plan-hash SHA256]`: reconciles only directory links managed by Skillzentrale and their lock references. Cleanup eligibility depends solely on whether an executable is found; configuration, Skills Root or project residue is not installation evidence. For an uninstalled Agent, a managed link whose physical root is not used by any installed Agent is removed together with that Agent's lock reference; if an installed Agent uses the physical root, the link and lock references are kept. For an installed Agent, missing links recorded in the lock are restored when the canonical entity exists, offline, without mutating the lock or pushing other central skills. Managed broken links to missing entities are removed; when an installed Agent's lock still references a missing entity, the lock reference is kept and `MISSING_ENTITY` is reported under `unresolved`, with exit 0 and a warning. A restore location blocked by an unmanaged target is reported as `TARGET_CONFLICT`. It never deletes canonical entities, unmanaged directories or copies, and performs no adoption or purge; a physical root equal to the Canonical Store is skipped. Results include `actions`, `removed_links`, `restored_links`, `removed_lock_references`, and `unresolved`; `--dry-run` shows only the plan and unresolved items.
- `sync --global|--project`: restores pinned commits and links from the lock; a non-Git lock without a commit reports the limitation.
- `doctor`: read-only checks for broken links, unmanaged links, drift, invalid skills and corrupt locks; exits 2 when issues exist.

Cleanup note: ownership is proven by the corresponding skill lock entry's `agents`, and user links without a lock association are preserved; `--agent` removes only the selected Agent's lock reference. Failure to read an existing Agent root or entry returns `PARTIAL_FAILURE`, and every managed broken link reports `MISSING_ENTITY`.

## EXAMPLES

```sh
skillzentrale agent list
skillzentrale agent scan
skillzentrale agent scan --all
skillzentrale agent show dsh --project
skillzentrale agent add my-agent --name "My Agent" --global-root .my-agent/skills --command my-agent
skillzentrale skill list
skillzentrale skill list --updatable
skillzentrale skill add ./skills --list --json --exclude 'draft-*'
skillzentrale skill add ./skills --skill example --agent dsh --global --dry-run
skillzentrale skill add ./skills --skill example --agent dsh --global --yes
skillzentrale skill add ./skills --all --agent dsh --global --dry-run
skillzentrale skill add ./skills --all --skip-existing --agent dsh --global --yes
skillzentrale skill remove example --agent dsh --global --dry-run
skillzentrale skill clean --global --dry-run
skillzentrale skill clean --project --agent dsh --json --yes
skillzentrale doctor --json
```

## EXIT STATUS

`0` success; `1` argument, conflict, I/O, network/source or safety failure; `2` `doctor` found actionable issues. `skill clean` `unresolved` items (such as `MISSING_ENTITY`) are a successful result with warnings and exit 0. For scripts use the exit code with JSON `ok/error.code` or `doctor.result.healthy`.

## ENVIRONMENT

`SKILLZENTRALE_HOME` overrides the user home for isolation. Otherwise `USERPROFILE` on Windows or `HOME` on Unix is used. `PATH` and `PATHEXT` guide read-only program discovery.

## FILES

`~/.agents/skills` user canonical store; `<project>/.agents/skills` project store; `~/.skillzentrale/config.json` custom adapters; `~/.skillzentrale/lock.json` global lock; `<project>/skillzentrale-lock.json` project lock; `~/.skillzentrale/creation-skills` creation cache; `~/.skillzentrale/backups` redirect backups.

## SEE ALSO

[Installation](installation.md) · [DSH plugin](dsh-plugin/installation.md) · [Troubleshooting](troubleshooting.md) · [Specification](../../SPEC-v0.3.md)
