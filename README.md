# mcp-server-filesystem-rust

Rust implementation of an MCP filesystem server that accepts allowed directories as positional arguments and exposes this tool surface:

- `create_directory`
- `directory_tree`
- `edit_file`
- `get_file_info`
- `list_allowed_directories`
- `list_directory`
- `list_directory_with_sizes`
- `move_file`
- `read_file`
- `read_media_file`
- `read_multiple_files`
- `read_text_file`
- `search_files`
- `write_file`

## Build

```bash
cargo build --release
```

## Run

Pass allowed directories as positional arguments:

```bash
./target/release/mcp-server-filesystem-rust \
  /absolute/path/to/workspace \
  /absolute/path/to/another/allowed/root
```

Use only the roots you actually want this server to access.

## Migration from Node package

Current command pattern:

```bash
npx -y @modelcontextprotocol/server-filesystem \
  /absolute/path/to/workspace \
  /absolute/path/to/another/allowed/root
```

Rust replacement command:

```bash
./target/release/mcp-server-filesystem-rust \
  /absolute/path/to/workspace \
  /absolute/path/to/another/allowed/root
```

## Use With AI Clients

Build the server first:

```bash
cargo build --release
```

In the examples below, replace:

- `/absolute/path/to/mcp-server-filesystem-rust/target/release/mcp-server-filesystem-rust` with the path to your built binary
- `/absolute/path/to/workspace` and `/absolute/path/to/another/allowed/root` with the directories you want the server to expose

### Claude Code

Claude Code supports project-scoped MCP servers through a `.mcp.json` file in the repo root.

```json
{
  "mcpServers": {
    "filesystem-rust": {
      "command": "/absolute/path/to/mcp-server-filesystem-rust/target/release/mcp-server-filesystem-rust",
      "args": [
        "/absolute/path/to/workspace",
        "/absolute/path/to/another/allowed/root"
      ]
    }
  }
}
```

You can also add the server from the CLI:

```bash
claude mcp add --scope project filesystem-rust -- \
  /absolute/path/to/mcp-server-filesystem-rust/target/release/mcp-server-filesystem-rust \
  /absolute/path/to/workspace \
  /absolute/path/to/another/allowed/root
```

After adding it, open Claude Code in the target project and use `/mcp` to confirm the server is connected.

### Codex

Codex supports stdio MCP servers through `~/.codex/config.toml` or project-scoped `.codex/config.toml`.

```toml
[mcp_servers.filesystem-rust]
command = "/absolute/path/to/mcp-server-filesystem-rust/target/release/mcp-server-filesystem-rust"
args = ["/absolute/path/to/workspace", "/absolute/path/to/another/allowed/root"]
```

You can also add it with the CLI:

```bash
codex mcp add filesystem-rust -- \
  /absolute/path/to/mcp-server-filesystem-rust/target/release/mcp-server-filesystem-rust \
  /absolute/path/to/workspace \
  /absolute/path/to/another/allowed/root
```

Then run `codex mcp list` or use `/mcp` in the Codex TUI to verify it is active.

### GitHub Copilot

GitHub Copilot CLI can add local stdio MCP servers with `copilot mcp add`.

```bash
copilot mcp add filesystem-rust -- \
  /absolute/path/to/mcp-server-filesystem-rust/target/release/mcp-server-filesystem-rust \
  /absolute/path/to/workspace \
  /absolute/path/to/another/allowed/root
```

In interactive mode, you can also use `/mcp add`, choose `STDIO`, and enter the same command and roots there.

If you are using Copilot in an IDE that supports MCP configuration, prefer a local or stdio server entry and reuse the same binary path and allowed roots.

## Notes

- The server accepts both newline-delimited JSON-RPC and `Content-Length` framed JSON-RPC over stdio.
- Filesystem operations are relative to the directories opened when the server starts. Use the configured root spelling or its canonical path. Requests containing parent-directory components are rejected.
- File reads, edits, and writes require a regular file and do not follow a final symlink. Directory listings report links as links, and recursive tools do not descend into linked directories. Only configure roots whose contents and mounts are appropriate to share with the client.
- Moves refuse to replace existing destinations. macOS and Linux use the filesystem's atomic no-replace operation. On other platforms, avoid concurrent writers at the move destination.
- Requests are limited to 2 MiB, headers to 16 KiB, and batches to 32 messages. A rejected frame ends the stdio session. File reads and edited files are limited to 4 MiB, and multi-file reads share a 4 MiB budget. Listings and recursive tools inspect at most 4,096 entries, and recursive tools descend at most 32 levels.
- `read_file` is kept as a compatibility alias for `read_text_file`.
- Repo-local security automation lives in `scripts/security/`, `.pre-commit-config.yaml`, and `.github/workflows/security.yml`.
