# Troubleshooting

- **`skillzentrale` not found**: add the extracted Release directory to PATH and reopen the terminal; configure `binaryPath` for the plugin if needed.
- **Agent absent from `scan`**: check `agent list` for support, then inspect program/config/root evidence with `agent show <id>` and its two scopes. Add unlisted adapters with `agent add`.
- **`UNKNOWN_AGENT`**: fix the ID or use a compatibility alias; unknown filters fail instead of returning an empty success.
- **`INVALID_CONFIG` / `CONFIG_*`**: inspect `version: 1` and fields in `~/.skillzentrale/config.json`; corrupt configuration is not ignored.
- **`CONFLICT`**: a different entity with the same name exists in the canonical store. Inspect both; no merge is attempted.
- **`MODIFIED` / `LOCK_MODIFIED`**: local content differs from the lock. Keep the edit and use doctor rather than overwriting it.
- **`AGENT_SCOPE_UNSUPPORTED`**: that Agent has no root for the requested scope; project-only adapters reject global operations.
- **`LINK_CREATE_FAILED`**: check local-volume targets, permissions and collisions. Windows Junction does not support mapped network drives; do not mask this with manual copies.
- **`skill list --updatable` exits non-zero**: network/source resolution errors are explicit; plain `skill list` is offline for local inspection.
- **`doctor` exits 2**: problems such as broken links, drift or bad locks were found. Read `issues`; this is a diagnostic status, not a crash.
- **Plugin tools missing**: check DSH version, applied bundle, CLI PATH and row config. Creation actions also need the Web carrier.
- **Creation failed or no result**: inspect the localized Client receipt and Host error code; verify GitHub and home-directory permissions. Do not blind-retry. If a verified cache exists, explicitly use `/skillzentrale-create-cached`.
- **No implement after grill**: it requires a real `/grill-with-docs` invocation and a normally completed turn. Cancel/error/ordinary messages do not advance; check winner conflicts.
- **No message after creation**: this is intentional. Open the returned Session and personally send `/grill-with-docs`, then `/implement`.
- **Old version reported**: `skillzentrale --version` must be 0.2.0. Replace old binaries with the matching v0.2.0 archive and recompose the plugin.
