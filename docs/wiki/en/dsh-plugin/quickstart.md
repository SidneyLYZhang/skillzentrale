# DSH plugin quickstart

1. Install the CLI from a Release and verify `skillzentrale --version` is `0.3.2`.
2. Install and enable `local.skillzentrale.dsh` in Plugins, then open a new Session.
3. Ask the Agent to call read-only `skillzentrale_query` with `action: "agent.list"`; use `agent.scan` (optionally with `all: true`) to distinguish Installed Agents from other actually detected states, and `skill.available` with a source to list available skills (read-only, but may access the network); then `skill.list`.
4. Send `/skillzentrale-create`. The localized Client action waits for the Host to fetch and verify upstream workflows and create a Session; it never sends a prompt on your behalf.
5. Open that Session from Sessions and personally send `/grill-with-docs <requirements>`. Only a genuine grill invocation followed by normal completion exposes `/implement`.
6. Review the design and personally send `/implement`. Only a genuine implement invocation exposes `writing-for-agents` to the model for authoring and verification.
7. Use `skillzentrale skill list` to inspect the resulting skill and links. If GitHub is unavailable, the old cache is never used automatically; explicitly call `/skillzentrale-create-cached`.
