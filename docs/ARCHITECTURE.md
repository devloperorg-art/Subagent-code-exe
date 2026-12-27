# Architecture

## Runtime layers

1. **Desktop shell** — Dioxus desktop UI; all orchestration and security decisions remain in Rust services.
2. **Lead AI** — owns project requirements, planning, agent lifecycle, review decisions, and completion criteria.
3. **Agent factory** — creates typed, bounded agent instances with explicit provider/model and credential references.
4. **Orchestration** — task dependency graph, bounded scheduling, structured agent message bus, cancellation, and recovery.
5. **Shared workspace** — project-scoped files, version-control checkpoints, file ownership, and controlled integration.
6. **Verification** — command allowlists, test/build execution, captured exit codes and output, and evidence-backed completion.
7. **Integrations** — provider adapters, MCP servers, and plugins, each behind explicit permission boundaries.

## Core invariants

- Agent configuration stores a credential reference, never a raw API key.
- Agent count and task concurrency are bounded.
- Messages are structured, timestamped, and attributable.
- Task completion requires verification evidence.
- Tool execution is denied unless the agent has the specific capability and the operation is approved by policy.
- External content is untrusted input and cannot grant itself permissions.
