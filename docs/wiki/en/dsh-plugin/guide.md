# Guide

## Tools

| Tool | Semantics |
| --- | --- |
| `skillzentrale_query` | Read-only `agent.scan/list/show`, `skill.list/show`, `doctor`; creates no files. |
| `skillzentrale_mutate` | `action: "plan"` previews allowed operation/arguments. Review with the user. `action: "apply"` repeats the same arguments with `expectedPlanHash` and `confirm: true`. |

Only `skill.add/adopt/update/remove` are exposed. `agent redirect` and `--purge` are user-only CLI operations. The plugin invokes the Rust binary with an argument array, never through a shell, and rejects a changed plan.

## Skills and links

User-level canonical entities live in `~/.agents/skills`; Agents read them through directory links. Normal add does not duplicate entities. Adoption deduplicates equal hashes, update protects local edits, and remove defaults to removing links only. Doctor reports drift/problems; explicit CLI `--purge` is the only entity deletion path.

## Commands and language

`/skillzentrale-create` tries the latest upstream. `/skillzentrale-create-cached` explicitly permits the last verified cached commit. Both create a Session only and send no prompt. Menu labels, results and English fallback follow the active DSH locale; CLI remains English.

Receipts include the Session ID, full commit, digest and `promptSent: false`. Queue/HTTP acceptance is not skill completion; open the Session in Sessions. Creation stages live in Host process memory and reset when the host restarts.
