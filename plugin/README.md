# Skillzentrale DSH plugin

This local bundle adds local skill management tools and a thin bilingual Client companion. It requires the Rust `skillzentrale` binary on `PATH`, or a `binaryPath` in this plugin row's configuration. No npm dependencies or install scripts are needed.

Use Plugins > Add plugin to install this directory, then enable its row and verify tools and skills in a new session. The guide is in the repository documentation. Agent tools never expose `agent redirect` or `--purge`.

## Localized creation commands

The menu rows `/skillzentrale-create` and `/skillzentrale-create-cached` are Client command contributions. Their labels and descriptions use the live DSH locale (`en` or `zh`, with the locale service's English fallback), so changing Settings > General updates the next menu pass without reloading.

The action sends a same-origin authenticated request to `/skillzentrale/create`. The authenticated Host route validates a JSON body of at most 4096 bytes, an owner peer, a same-origin request, and the `X-Skillzentrale-Action: create` header. It resolves the calling Agent by session ID and runs an internal Host transport command only for that request. That command is registered transiently under the different internal name `skillzentrale-create-run`, so it does not occupy the public command name or become a permanently visible fixed-English row. The Host result text is English for `en` and Chinese for `zh` and also contains a machine-readable JSON receipt.

Neither the Client action nor the Host route sends a model prompt or invokes `/grill-with-docs` or `/implement`. The user opens the returned Session and personally sends those skills. Offline reuse is a separate explicit user action: `/skillzentrale-create-cached` sends `allowCached: true`; it is never the default.

The thin Client does not create a settings page or a management panel. Host-only environments without `webServer` keep the management tools but do not get the HTTP-backed creation action. DSH does not let a third-party Client contribution hide or relabel arbitrary Host command rows; this design avoids that limitation by not registering a permanent public Host command row with the user-facing name. Actual installation and visual verification in the running DSH application are still required before claiming that end-to-end UI behavior is verified.
