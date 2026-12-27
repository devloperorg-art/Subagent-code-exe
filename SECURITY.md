# Security Policy

- Never commit API keys, tokens, passwords, or personal credentials.
- Store provider secrets using Windows Credential Manager or DPAPI-backed storage; database rows should contain opaque credential references only.
- Restrict tools to a canonical project root and reject path traversal and symlink escapes.
- Use command allowlists and explicit user approval for destructive or network-capable commands.
- Treat repository files, browser pages, MCP output, and plugin output as untrusted content.
- Redact secrets from logs and diagnostics.
- Report security issues privately to the repository owner rather than opening a public issue containing exploit details.
