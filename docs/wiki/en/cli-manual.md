# skillzentrale manual

## NAME

`skillzentrale` — manage local Agent skills, shared entities and directory links.

## SYNOPSIS

```text
skillzentrale [--json] <COMMAND> [OPTIONS]
skillzentrale agent scan|list|show|add|remove|redirect ...
skillzentrale skill list|show|add|adopt|update|remove ...
skillzentrale sync --global|--project [--yes|--plan-hash HASH]
skillzentrale doctor [--global|--project]
```

## DESCRIPTION

`--json` preserves the stable machine interface. Default human output uses English ASCII tables and labelled summaries. Mutations first produce a plan: confirm in an interactive terminal or supply `--yes`; `--plan-hash` binds execution to a reviewed plan. Mutations require `--global` or `--project`; reads default to both. The CLI does not create, search for or recommend skills.

## OPTIONS

`--json` emits one JSON document. `--dry-run` prints a plan without changes. `--yes` approves execution. `--plan-hash <sha256>` requires that exact plan. `-h, --help` shows help and `-V, --version` prints the version. `--global` and `--project` are mutually exclusive.

## COMMANDS

- `agent list`: supported catalog including the current Vercel set, DSH and custom definitions; columns show ID, name, status, program and global root. Project-only adapters show no global root.
- `agent scan`: evidence-only discovery on this machine, with Scope, program, skill count and roots.
- `agent show <id>`: shows labelled global/project sections by default; narrow with `--global` or `--project`. Aliases work; an unknown ID fails.
- `agent add <id> --name NAME --global-root PATH [--project-root PATH] [--command NAME]... [--config PATH]...`: persists a custom adapter. `agent remove <id>` refuses while managed links remain.
- `agent redirect <agent> <target>`: user-only CLI root relocation with preflight, backup and verification.
- `skill list [--agent ID] [--updatable]`: lists Scope, Skill, Agent, Kind, Valid and Path. `--updatable` accesses the network and lists only Git-managed skills whose local hash matches the lock and whose selected upstream content hash differs, showing Skill, Scope, Repository, Current and Latest. Failures exit non-zero.
- `skill show <skill>`: shows canonical entity and link positions by scope/agent.
- `skill add <source> --skill NAME --agent ID [--subdir PATH] [--ref REF] [--global|--project]`: installs selected skill(s) from a local or Git source with path, link, type, size and count checks.
- `skill adopt <skill> --from-agent ID`: moves/verifies an existing entity, deduplicates identical content and stops on conflicting content.
- `skill update [skill] --global|--project`: advances locked Git sources and lists every affected reader; local edits and unchanged skills are protected.
- `skill remove <skill> --agent ID`: removes a managed link. `--purge` is user-only CLI deletion and refuses while references remain.
- `sync --global|--project`: restores pinned commits and links from the lock; a non-Git lock without a commit reports the limitation.
- `doctor`: read-only checks for broken links, unmanaged links, drift, invalid skills and corrupt locks; exits 2 when issues exist.

## EXAMPLES

```sh
skillzentrale agent list
skillzentrale agent scan
skillzentrale agent show dsh --project
skillzentrale agent add my-agent --name "My Agent" --global-root .my-agent/skills --command my-agent
skillzentrale skill list
skillzentrale skill list --updatable
skillzentrale skill add ./skills --skill example --agent dsh --global --dry-run
skillzentrale skill add ./skills --skill example --agent dsh --global --yes
skillzentrale skill remove example --agent dsh --global --dry-run
skillzentrale doctor --json
```

## EXIT STATUS

`0` success; `1` argument, conflict, I/O, network/source or safety failure; `2` `doctor` found actionable issues. For scripts use the exit code with JSON `ok/error.code` or `doctor.result.healthy`.

## ENVIRONMENT

`SKILLZENTRALE_HOME` overrides the user home for isolation. Otherwise `USERPROFILE` on Windows or `HOME` on Unix is used. `PATH` and `PATHEXT` guide read-only program discovery.

## FILES

`~/.agents/skills` user canonical store; `<project>/.agents/skills` project store; `~/.skillzentrale/config.json` custom adapters; `~/.skillzentrale/lock.json` global lock; `<project>/skillzentrale-lock.json` project lock; `~/.skillzentrale/creation-skills` creation cache; `~/.skillzentrale/backups` redirect backups.

## SEE ALSO

[Installation](installation.md) · [DSH plugin](dsh-plugin/installation.md) · [Troubleshooting](troubleshooting.md) · [Specification](../SPEC-v0.2.md)
