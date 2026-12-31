# Guide

## Tools

| Tool | Semantics |
| --- | --- |
| `skillzentrale_query` | Read-only actions: `agent.scan` (optional `all`), `agent.list`, `agent.show`, `skill.list`, `skill.show`, `skill.available`, `doctor`; creates or modifies no files. Scope is forwarded to the CLI for scope-aware queries. |
| `skillzentrale_mutate` | `action: "plan"` previews allowed operation/arguments. Review with the user. `action: "apply"` repeats the same arguments with `expectedPlanHash` and `confirm: true`. Allowed operations: `skill.add`, `skill.adopt`, `skill.update`, `skill.remove`, `skill.clean`. |

The plugin has only these two tools and no independent management page. Parameters use camelCase: `skipExisting`, `gitRef`, `fromAgent`, `expectedPlanHash`, `confirm`.

| Action | Parameters and semantics |
| --- | --- |
| `agent.scan` | Optional `all: true` adds other actually detected states; project-scope records still appear only when the calling Agent's current directory contains a project Skills Root with a direct entry. |
| `skill.available` | Required `source`; optional `subdir`, `gitRef`, `exclude`. Maps to `skill add --list` and lists source skills read-only; it reads a local or Git source (remote may need the network), is not a mutation, and does not accept scope. |
| `skill.add` | Required `source`, `agents`, and explicit `scope`; supply `skills` or `all: true` (mutually exclusive). Optional `skipExisting`, `exclude`, `subdir`, `gitRef`; `all` overwrite and `skipExisting` skip semantics match the CLI. |
| `skill.clean` | Required `scope`, optional `agent`. Reconciles only managed links and lock references and deletes no entities; missing entities keep their lock references and are reported under `unresolved`. |

`skill.adopt` uses `fromAgent` and `scope`, with either `skill` or `all: true` (mutually exclusive); `skill.update` uses `skills`, `scope`; `skill.remove` uses `skill`, `agent`, `scope`; `skill.show` uses `skill` and `agent.show` uses `agent`. `agent.list`, `agent.scan`, `agent.show`, `skill.list`, `skill.show`, and `doctor` accept optional `scope`.

The mutate tool allows only the five operations above and always requires an explicit scope; `skill.add` also requires agents. `--yes`, `agent redirect`, and `--purge` are never exposed; they remain user CLI operations. The plugin invokes the Rust binary with an argument array, never through a shell, and rejects a changed plan. Project operations always use the calling Agent's current working directory.

## Skills and links

User-level canonical entities live in `~/.agents/skills`; Agents read them through directory links. Normal add does not duplicate entities. Adoption deduplicates equal hashes, and `skill.adopt` with `all: true` adopts every eligible skill in one Agent root while skipping conflicts with a per-skill report; update protects local edits, and remove defaults to removing links only. Both single and batch adoption record or backfill lock ownership for managed links. Without `skipExisting`, `skill add` with `all` can overwrite same-name ordinary directories in the Canonical Store, including local modifications; its plan shows old and new hashes. `skill.clean` reconciles only managed links and lock references: it removes links uninstalled Agents no longer need (keeping those on a physical root still used by an installed Agent), restores locked links for installed Agents offline, and reports missing entities still referenced by installed Agents under `unresolved`; it deletes no canonical entities and does not drop installed Agents' missing-entity lock references. Entity deletion remains user-only via CLI `--purge`.

## Commands and language

`/skillzentrale-create` tries the latest upstream. `/skillzentrale-create-cached` explicitly permits the last verified cached commit. Both create a Session only and send no prompt. Menu labels, results and English fallback follow the active DSH locale; CLI remains English.

Receipts include the Session ID, full commit, digest and `promptSent: false`. Queue/HTTP acceptance is not skill completion; open the Session in Sessions. Creation stages live in Host process memory and reset when the host restarts.
