# CLAUDE.md — Cappy Bridge

A universal bridge to the file open in Figma, plus a Claude Code plugin on top of it. Overview: README.md.

## Layout

One Rust binary `cappy` (`src/`) and a JavaScript Figma plugin (`plugin/`).

- `src/server.rs` — server on `127.0.0.1:8788`; knows nothing about Figma, passes JSON between agent and plugin.
- `src/mcp.rs` — MCP server (`cappy mcp`), tool schemas and dispatch.
- `src/tools.rs` — export, tokens, assets, compare; `src/build.rs` — figma_build;
  `src/design_system.rs` — components and styles by name.
- `src/client.rs` — HTTP client; `src/token.rs` — key; `src/main.rs` — CLI.
- `src/install.rs` — `cappy install <app>`: writes `cappy mcp` into other MCP apps' configs; `cappy key --copy`.
- `bin/launch.sh` — started by the plugin: finds, downloads (Releases) or builds `cappy`.
- `plugin/code.js` — operations (`OPS`) and $-wrappers; the list is in the file header.
- `skills/cappy-bridge/SKILL.md` — how Claude uses the bridge (kept in English to save tokens).

## Rules

- Universal: no project-specific logic (particular files, design systems, projects) in `src/` or `plugin/`.
- Full variable names, no abbreviations; a short `e` is fine for errors only.
- Rust: small well-known crates are fine (see `Cargo.toml`); add new ones only when needed.
- New plugin operation = `OPS` in `plugin/code.js` + its header + SKILL.md + the `enum` in `src/mcp.rs` if needed.
- `cappy mcp` owns stdout for the MCP protocol: log to stderr only.
- The bridge key is `~/.cappy-bridge/token`. It is a secret: never print it.
- User-facing text (errors, plugin UI, README) is in Russian.

## Workflow

- After changing `src/`: `cargo build --release && cp target/release/cappy bin/`, restart the Claude Code session.
- After changing `plugin/`: the user reruns the plugin in Figma.
- Check: `curl -s 127.0.0.1:8788/ping`, `target/release/cappy hello`, `claude plugin validate .`;
  MCP via JSON-RPC on stdin: `initialize` → `tools/list` → `tools/call figma_status`.
- After changing tools or the plugin: `python3 scripts/check.py "<open file name>"` — every tool through MCP
  in the open file (creates and removes `cappy-check` nodes); without a file name only the tool list (also in CI).
- Commit and push straight to `main`.
- Release: bump the version in `.claude-plugin/plugin.json` and `Cargo.toml`, then an annotated tag whose
  text is the release notes (what's new, how it was checked): `git tag -a v1.1.0 --cleanup=verbatim -F notes.md && git push origin v1.1.0`
  (`--cleanup=verbatim` keeps `## ` headings — without it git drops lines starting with `#`).
  `.github/workflows/release.yml` builds all platforms.
- Plans and known problems live in GitHub Issues. Update README.md when install, tools or API change.
