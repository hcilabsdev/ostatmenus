# OpenStatMenus Plugin for Antigravity

Integrates the pure-Rust **OpenStatMenus** MCP server (`ostatmenus mcp --redact`) and the bundled `openstatmenus` SRE & diagnostics Agent Skill directly into Antigravity.

## Prerequisites
Install `ostatmenus` via Homebrew (`brew install --cask https://raw.githubusercontent.com/hcilabsdev/ostatmenus/main/packaging/homebrew/Casks/openstatmenus.rb`), GitHub Releases, or `cargo build --release -p ostat-app`.

## Local Install
Copy `packaging/antigravity-plugin/` to `~/.gemini/config/plugins/openstatmenus/` and enable it in **Plugins**.
