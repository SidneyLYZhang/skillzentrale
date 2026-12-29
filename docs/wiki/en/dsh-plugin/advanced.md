# Advanced operation

## Responsibility boundary

The Host owns tools, plan hashing, authenticated HTTP routing, upstream caching and Session creation. The thin Client only registers localized commands and displays receipts; there is no standalone management page. Tool invocations use the calling Agent's working directory so project operations target the current workspace.

## Creation and safety

The Client sends `/skillzentrale/create` a same-origin JSON request with a dedicated action header. The route requires an owner peer, same-origin request, permitted Content-Type and at most 4096 bytes. It resolves the caller Session, registers a short-lived internal transport command and removes it on every exit. It never calls `sessionController.prompt` or fabricates skill-invocation.

Upstream is `mattpocock/skills`. A creation resolves a full latest commit and downloads its tar.gz. Staging rejects traversal, links, duplicate entries and size/count violations; UTF-8/frontmatter/invocation contracts and content digests are verified before an atomic immutable cache publish keyed by commit/digest. Network failure never silently selects an old cache.

Gating is fail-closed: initially only the `grill-with-docs` user face exists; after a genuine invocation and completed turn the `implement` user face opens; only a genuine implement invocation exposes `writing-for-agents` to the model. Cancel/error/ordinary turns do not advance. The actual provider winner is checked before opening so a shadowed skill fails closed.

## State, failures and extension

The Agent catalog contains the current Vercel table, DSH and validated definitions from `~/.skillzentrale/config.json`; old IDs remain aliases. Custom definitions carry metadata and do not execute commands. High-risk root redirect and entity purge stay in the user CLI.

Stages are in-memory Host state, not a new persisted Session event. The plugin has no npm dependencies. The Rust core owns links: Junction on Windows, symbolic links on Unix, with no silent copy fallback.
