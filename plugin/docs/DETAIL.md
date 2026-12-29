![Skillzentrale creation Session and localized command guidance](preview.svg)

# Skillzentrale

Manage local Agent skills from DeepSeek Harness with explicit plans, shared directory links and a guided skill-creation workflow.

## What it does

- Lists supported Agents and shows what is actually detected on this machine.
- Reads local skills, shared entities, links and diagnostics without changing files.
- Plans add/adopt/update/remove operations and applies only the exact reviewed plan hash with explicit confirmation.
- Starts a guided creation Session from freshly fetched, commit-pinned workflows.

## Use it

Call the read-only `skillzentrale_query` tool for inventory or diagnosis. Use `skillzentrale_mutate` first with `action: "plan"`, review the returned preview and hash, then call `action: "apply"` with that hash and `confirm: true` only after the user approves. The Agent tools never expose skill-root redirection or entity purge.

Use `/skillzentrale-create` to refresh the latest upstream workflows and create a Session. No prompt is sent automatically. Open the returned Session from Sessions and personally send `/grill-with-docs`; after review, personally send `/implement`. The plugin exposes `grill-with-docs` first, then `implement` after a real grill call and completed turn, then `writing-for-agents` after a real implement call. Use `/skillzentrale-create-cached` only when explicitly reusing the last verified cached commit offline.

## How it works

The Host owns tool registrations, action allow-lists, subprocess calls, authenticated creation route, cache verification and per-Session skill gates. The thin Client registers live localized menu contributions and displays Host receipts. An action sends only a same-origin, owner-authenticated request; it is not a model prompt or a user skill invocation.

## Configuration and limits

Ensure the Rust `skillzentrale` binary is on `PATH`, or set `binaryPath` in the plugin row. Optional fields are `cacheRoot` and `timeoutMs`. There is no independent management page. Creation requires the Web/HTTP carrier and GitHub access; the cached action is an explicit offline choice. Creation stages live for the plugin process lifetime, and failed or cancelled turns never advance them. See the package README for the full tool table, verification steps and remaining validation limits.
