# Skillzentrale DSH plugin

Skillzentrale adds local skill management to DeepSeek Harness. The Host half owns tools, validation, state and Session creation; the thin Client half contributes localized commands and displays the Host receipt. It never exposes skill-root redirection or shared-entity deletion to an Agent.

## Features

- Read local Agent and skill inventory, list skills available in an explicit source, and run link diagnostics.
- Produce a change plan, then apply the exact reviewed plan by hash and explicit confirmation. Includes batch installation and cleanup of managed links.
- Create a dedicated skill-creation Session from the newest verified `mattpocock/skills` workflows without sending a prompt on your behalf.
- Provide live English and Chinese command labels/descriptions and localized results using DSH's active locale.

## Requirements and installation

- DSH `0.4.0-rc.1` (declared as `engines.dsh: ^0.4.0-rc.1`).
- This plugin version is `0.3.5`; it requires the matching `skillzentrale` 0.3.5 Rust CLI on `PATH`, or `binaryPath` in this plugin row's configuration. No npm dependencies or install scripts are required.
- Install from **Plugins → Add plugin → local directory** (or unzip the Release plugin archive and select that directory). Enable the row, then open a new Session. Do not add obsolete `dsh.meta`, `dsh-plugin.json` or host-descriptor files; the installed DSH 0.4 contract uses the bundle manifest, `engines.dsh`, locale metadata, icon and `meta.detail`.

## Usage

| Entry | What it does |
| --- | --- |
| `/skillzentrale-create` | Fetch and verify the latest upstream commit, cache it immutably, then create a Session inheriting the caller's Workspace and preset. Show the receipt and next step; send no prompt. |
| `/skillzentrale-create-cached` | Same flow, but explicitly permits reusing the last verified cached commit when GitHub is unavailable. |
| `skillzentrale_query` tool | Read-only actions: `agent.scan` (optional `all`), `agent.list`, `agent.show`, `skill.list`, `skill.show`, `skill.available`, `doctor`. `skill.available` runs `skill add --list` with `source`, `subdir`, `gitRef`, and `exclude`; it may access local or Git sources but never mutates. Scope is forwarded for scope-aware queries that support it. |
| `skillzentrale_mutate` tool | `plan` calls the CLI preview; `apply` re-plans, requires the exact `expectedPlanHash` plus `confirm=true`. Allowed operations: `skill.add`, `skill.adopt`, `skill.update`, `skill.remove`, `skill.clean`. `skill.add` accepts `all`, `skills`, `skipExisting`, `exclude`, `subdir`, and `gitRef`; `agents` and explicit scope remain required, and `all` and `skills` are mutually exclusive. `skill.adopt` accepts `skill` or `all: true` (mutually exclusive), `fromAgent`, and scope. `skill.clean` requires scope and accepts optional `agent`. |

Parameter names are camelCase (`skipExisting`, `gitRef`, `fromAgent`, `expectedPlanHash`). The plugin never exposes `--yes`, skill-root redirection, or shared-entity purge. Project operations use the calling Agent's working directory. The two tools above are the entire tool surface; there is no management page.

After `/skillzentrale-create`, open the returned Session from **Sessions** and personally send `/grill-with-docs`. The plugin opens only the `grill-with-docs` user face initially. After a real grill invocation and a completed turn it exposes the `implement` user face; after a genuine implement skill invocation it exposes `writing-for-agents` to the model. Cancellation or errors do not advance. The plugin never sends these skill calls for you.

## How it works

| Seam | Responsibility |
| --- | --- |
| Host tools | Allow-list actions and arguments, invoke the Rust binary directly with an argument array (no shell), forward scope, map the caller Agent's working directory, and enforce plan-hash approval. |
| Host HTTP action | Authenticated, owner-only, same-origin endpoint with a required action header and 4096-byte streaming limit; resolves the calling Session and creates the new Session. |
| Creation runtime | Resolves a full commit, downloads a verified tar archive, validates paths/types/sizes/frontmatter, publishes an immutable cache, and gates skill faces per Session. |
| Thin Client | Registers localized live menu labels/actions with DSH locale, posts the create request, and shows the Host info/error receipt with `input.notify`. |

Data flow: Client action → authenticated Host route → short-lived internal command execution → upstream refresh + Session creation → localized result text with JSON receipt → Client notification. The internal transport command is registered only during the request and disposed immediately; the stable public menu is Client-owned.

## Configuration

Set these on the plugin row's `config`:

| Field | Default | Meaning |
| --- | --- | --- |
| `binaryPath` | `skillzentrale` | Rust CLI executable path or name. |
| `cacheRoot` | `~/.skillzentrale/creation-skills` | Immutable creation-skill cache. |
| `timeoutMs` | `120000` | CLI subprocess timeout. |

## Verification

1. Confirm the plugin appears enabled in Plugins with English or Chinese metadata and icon.
2. In a new Session call `skillzentrale_query` with `action: "agent.list"`; verify JSON/table output and no mutations. Check `agent.scan` with `all: true` and `skill.available` against a known local source; the latter is still read-only.
3. Verify `skillzentrale_mutate` rejects apply without matching plan hash and confirm, and does not offer `--yes`, redirect, or purge. Preview `skill.add` with `all`, `skill.adopt` with `all`, and `skill.clean`; confirm plan hashes bind the reviewed arguments.
4. Switch DSH language between English and Chinese; the next command menu pass and the next create result should use that language, with English fallback.
5. Run `/skillzentrale-create`; verify a new Session appears, the receipt contains session ID, commit, digest and `promptSent: false`, and no message was automatically sent. Then personally exercise `/grill-with-docs` and `/implement` in order.

## Known limits

- The plugin has no standalone management page. The thin Client cannot relabel arbitrary Host command rows, so the public create actions are Client contributions and the Host transport command remains internal.
- The HTTP-backed create action requires DSH Web/HTTP carrier (`webServer`); headless hosts retain the management tools only.
- `skill.available` is read-only but reads an explicit local or Git source, so remote sources require access and may need the network. It is never a mutation.
- `skill.clean` reconciles only managed links and lock references. Missing entities still referenced by an installed Agent remain in the lock and are reported under `unresolved`; the command may exit 0 with those warnings. It never deletes canonical entities, unmanaged directories, or copies; `--purge` stays CLI-only.
- `skill.add` with `all` can overwrite same-name ordinary canonical directories, including local modifications, unless `skipExisting` is set; a successful overwrite keeps no persistent backup. Review the plan and its old/new hashes before apply.
- Every creation fetch requires GitHub access. Offline cached reuse is never automatic. A Session created while skill registration was unavailable returns a partial receipt and does not send a prompt.
- Creation stages are process-memory state for the lifetime of the plugin; they are not persisted as a new Session event type.
- The Rust binary must be installed and on `PATH` (or configured); a missing binary fails the affected tool call.
- DSH UI rendering and the full creation journey require validation in the installed DSH environment; Node behavior tests do not substitute for that check.

## Development checks

From the repository root run `node scripts/validate-plugin.mjs`, `node plugin/scripts/check.mjs`, and each file under `plugin/test/*.test.js` (or `node --test plugin/test/*.test.js` outside the restricted subagent sandbox). The package requires no build step.
