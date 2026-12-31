# Install the DSH plugin

## Requirements

You need DSH `0.4.0-rc.1` with support for this bundle (`engines.dsh` accepts `^0.4.0-rc.1`) and the `skillzentrale` 0.3.2 CLI on PATH, installed from a Release as described in [CLI installation](../installation.md). This plugin version is 0.3.2 and has no npm dependencies or install scripts.

## Install from the official UI

1. Download and extract `skillzentrale-dsh-plugin.zip` from the [v0.3.2 Release](https://github.com/SidneyLYZhang/skillzentrale/releases/tag/v0.3.2), or use the repository's `plugin/` directory.
2. Open **Plugins**, add a local plugin/directory, and select the directory containing `package.json` (not its parent or `lib`).
3. Enable the `local.skillzentrale.dsh` row and check its English/Chinese title, description, icon and details for compatibility diagnostics.
4. Reload or open a new Session to verify tools and skills. A third-party plugin executes Host code: install only verified sources.

In an automation Session, the official `plugin_manager(action="install_bundle", target="<absolute>/plugin")` is supported. Treat `application: "applied"` as live; follow any override, failure or restart requirement. Do not hand-edit profile configuration.

## Configuration

Set `binaryPath` (default `skillzentrale`), `cacheRoot` (default `~/.skillzentrale/creation-skills`) or `timeoutMs` (default `120000`) on the plugin row; only overrides are needed. Creation actions require the Web/HTTP carrier, while headless hosts retain management tools.

## Verify, upgrade and uninstall

In a new Session call `skillzentrale_query` with `action: "agent.list"` and expect `ok: true`; check `agent.scan` (optionally with `all: true`) and `skill.available` with a known source for read-only listing. Call the mutate tool with `action: "plan"` to observe a plan hash; `skill.clean` and `skill.add` with `all` must likewise be planned first and applied by hash. Switch DSH language and confirm the next menu pass and results localize. After a creation action, open the returned Session and personally send `/grill-with-docs`.

After upgrading the CLI, reinstall or recompose the plugin from the matching bundle. Disabling/removing the bundle in Plugins stops its code; this does not remove shared skills or `~/.skillzentrale` caches.
