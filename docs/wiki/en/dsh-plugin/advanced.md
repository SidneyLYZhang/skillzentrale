# Advanced operation

## Responsibility boundary

The Host owns tools, plan hashing, authenticated HTTP routing, upstream caching and Session creation. The thin Client only registers localized commands and displays receipts; there is no standalone management page, and the public tools remain only `skillzentrale_query` and `skillzentrale_mutate`. Tool invocations use the calling Agent's working directory so project operations target the current workspace; scope-aware queries forward the caller's scope to the CLI.

## Queries, batch install and cleanup

- Queries: `agent.scan`'s `all` only widens detection states; `skill.available` reads an explicit source through `skill add --list`. It is read-only but accesses a local or Git source, and remote sources may need the network, so it is not a mutation. `agent.scan`, `agent.list`, `agent.show`, `skill.list`, `skill.show`, and `doctor` accept optional scope; `skill.available` does not accept scope.
- Mutations: `skill.clean` is new; `skill.add` supports `all`, `skipExisting`, `exclude`, `subdir`, and `gitRef`. `all` and `skills` are mutually exclusive, while `agents` and explicit scope remain required. `skill.clean` requires scope and accepts optional `agent`. Every operation still plans first and applies with the exact `expectedPlanHash` and `confirm=true`; `--yes`, redirect, and purge are never exposed.
- Boundaries are unchanged: `skill.clean` reconciles only managed links and lock references and deletes no entities or unmanaged content; `skill.add --all` overwrites same-name ordinary directories in the Canonical Store only when all skills are explicitly selected, rolls back on failure, and keeps no old-content backup after success.

## Creation and safety

The Client sends `/skillzentrale/create` a same-origin JSON request with a dedicated action header. The route requires an owner peer, same-origin request, permitted Content-Type and at most 4096 bytes. It resolves the caller Session, registers a short-lived internal transport command and removes it on every exit. It never calls `sessionController.prompt` or fabricates skill-invocation.

Upstream is `mattpocock/skills`. A creation resolves a full latest commit and downloads its tar.gz. Staging rejects traversal, links, duplicate entries and size/count violations; UTF-8/frontmatter/invocation contracts and content digests are verified before an atomic immutable cache publish keyed by commit/digest. Network failure never silently selects an old cache.

Gating is fail-closed: initially only the `grill-with-docs` user face exists; after a genuine invocation and completed turn the `implement` user face opens; only a genuine implement invocation exposes `writing-for-agents` to the model. Cancel/error/ordinary turns do not advance. The actual provider winner is checked before opening so a shadowed skill fails closed.

## State, failures and extension

The Agent catalog contains the current Vercel table, DSH and validated definitions from `~/.skillzentrale/config.json`; old IDs remain aliases. Custom definitions carry metadata and do not execute commands. High-risk root redirect and entity purge stay in the user CLI.

Stages are in-memory Host state, not a new persisted Session event. The plugin has no npm dependencies. Agent tools do not expose `--yes`, redirect, or purge. The Rust core owns links: Junction on Windows, symbolic links on Unix, with no silent copy fallback.
