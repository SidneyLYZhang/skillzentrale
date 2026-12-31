![Skillzentrale creation Session and localized command guidance](preview.svg)

# Skillzentrale

Manage local Agent skills from DeepSeek Harness with explicit plans, shared directory links and a guided skill-creation workflow.

## What it does

- Lists supported Agents and shows what is actually detected on this machine. `agent.scan` defaults to Installed Agents and accepts `all` for other detected states.
- Reads local skills, shared entities, links and diagnostics without changing files, and lists skills in an explicit source with read-only `skill.available`.
- Plans add/adopt/update/remove/clean operations and applies only the exact reviewed plan hash with explicit confirmation. `skill.add` supports batch selection with `all`, `skipExisting`, `exclude`, `subdir` and `gitRef`; `skill.adopt` supports single-skill adoption or `all: true` for every eligible skill in one Agent root; `skill.clean` reconciles only managed links and lock references.
- Starts a guided creation Session from freshly fetched, commit-pinned workflows.

## Use it

Call the read-only `skillzentrale_query` tool for inventory or diagnosis. `skill.available` is read-only too, but it reads an explicit local or Git source and may use the network. Use `skillzentrale_mutate` first with `action: "plan"`, review the returned preview and hash, then call `action: "apply"` with that hash and `confirm: true` only after the user approves. The Agent tools never expose `--yes`, skill-root redirection or entity purge. `skill.clean` only reconciles managed links and lock references: it removes unneeded links and lock references and restores missing locked links; it never deletes canonical entities, unmanaged directories or copies.

Use `/skillzentrale-create` to refresh the latest upstream workflows and create a Session. No prompt is sent automatically. Open the returned Session from Sessions and personally send `/grill-with-docs`; after review, personally send `/implement`. The plugin exposes `grill-with-docs` first, then `implement` after a real grill call and completed turn, then `writing-for-agents` after a real implement call. Use `/skillzentrale-create-cached` only when explicitly reusing the last verified cached commit offline.

## How it works

The Host owns tool registrations, action allow-lists, subprocess calls, authenticated creation route, cache verification and per-Session skill gates. The thin Client registers live localized menu contributions and displays Host receipts. An action sends only a same-origin, owner-authenticated request; it is not a model prompt or a user skill invocation.

## Configuration and limits

Ensure the Rust `skillzentrale` binary (`0.3.5` for this plugin version) is on `PATH`, or set `binaryPath` in the plugin row. Optional fields are `cacheRoot` and `timeoutMs`. There is no independent management page. `skill.clean` may report unresolved missing entities and still exit 0; it keeps installed Agents' lock references and never deletes entities. `skill.add` with `all` can overwrite same-name ordinary canonical directories unless `skipExisting` is set, without a persistent backup; review the plan first. Creation requires the Web/HTTP carrier and GitHub access; the cached action is an explicit offline choice. Creation stages live for the plugin process lifetime, and failed or cancelled turns never advance them. See the package README for the full tool table, verification steps and remaining validation limits.
