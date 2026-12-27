# SubAgent Code

Rust-first, multi-provider AI software-development orchestration desktop application for Windows 10/11 x64.

> Status: initial implementation in progress. This repository is the source of truth; a checked-in source tree is not a claim that a Windows executable has already been built or tested.

## Product direction

SubAgent Code uses one user-selected Lead AI to plan a project, create specialist agents dynamically, coordinate tasks through a structured event/message bus, share project context, and require verification evidence before work is marked complete.

The architecture follows the supplied SubAgent Code reference: Lead AI → Agent Factory → specialist agents → shared workspace → orchestration and verification → deliverable software. Provider management, MCP, plugins, and permission controls are cross-cutting services.

## Workspace

- `crates/subagent-core`: provider-neutral domain types, agent factory, event bus, and task scheduling primitives.
- `apps/desktop`: Rust desktop shell and UI.
- `docs/`: architecture and security notes.
- `.github/workflows/`: Windows CI build and test pipeline.

## Development

Requirements: stable Rust toolchain with the `rustfmt` and `clippy` components.

```powershell
cargo fmt --all -- --check
cargo check --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --release -p subagent-desktop
```

The desktop app is intended to be built on Windows x64. Provider credentials are never committed; configure them in the application settings after the secure credential-store integration is available.

## Security

Tool execution must be permission-gated and constrained to a project workspace. Never paste API keys into issues, commits, logs, or agent prompts. See [SECURITY.md](SECURITY.md).
