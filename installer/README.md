# Leko macOS installer

`install.sh` installs a per-user `KeepAlive` LaunchAgent and native messaging host
manifests for Chrome, Vivaldi, and Edge. It never requests root; the agent runs as
the logged-in user and calls the `leko agent` CLI, which owns enforcement ticks.

## Build and install

```
cargo build --release --workspace
LEKO_EXTENSION_ID=<chrome-extension-id> ./installer/install.sh
```

`LEKO_BIN` and `NMH_BIN` can override the release binary paths. `DRY_RUN=1` prints
every action without writing files, which is also how the acceptance check verifies
idempotence. `uninstall.sh` reverses the install.

## .pkg layout

A distributable package can wrap these files without changing them:

```
leko.pkg/
  com.leko.enforcer.pkg      # payload: target/release/leko, leko-nmh, installer/*
  Distribution              # references the component package
  Resources/
    README.md
```

The post-install script should call `install.sh` with the extension id supplied by
the installer UI. Keep the private key and secrets out of the package.

## Heartbeat wiring

The extension connects to `com.leko.enforcer` over stdio. The host binary
(`leko-nmh`) is a length-framed echo channel; the Rust `ExtensionHandshake`
contract in `enforcers/browser/` interprets the extension state reported through
it. A missing or stale heartbeat fails closed while a block is locked.

## Blocked page smoke plan

Use this manual plan after a build, without changing live LaunchAgents or the
working project checkout during automated tests:

1. Start the local daemon on 127.0.0.1:8765 with a temporary rules store that
   contains one `specific_websites` rule for `example.com` and a short label.
2. Load `src/blocker-extension/` as an unpacked MV3 extension in a test browser
   profile and confirm the service worker connects to the local evaluator.
3. Navigate to `https://example.com`. Confirm the local `ui/blocked.html` opens
   once, shows exactly one scene and its two-line caption, and has no buttons,
   branding, domain text, or second pill.
4. Confirm the floating leko-pill speaks one deterministic explanation and shows
   one reply card containing the domain and rule reason.
5. Reload the blocked page twice within three seconds. Confirm no extra reply
   card appears.
6. Change the OS appearance and confirm the scene follows dark and light mode.
7. Hide the tab mid animation and confirm the scene pauses, then resumes on
   return. Enable reduced motion and confirm the scene renders once without a
   running animation loop.
8. Stop the temporary daemon and repeat the navigation. Confirm the local page
   still opens and the pill gives a generic explanation.

