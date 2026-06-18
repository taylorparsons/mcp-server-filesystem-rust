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

## Notes

- The server accepts both newline-delimited JSON-RPC and `Content-Length` framed JSON-RPC over stdio.
- Paths are validated against the configured allowed roots.
- `read_file` is kept as a compatibility alias for `read_text_file`.
- Repo-local security automation lives in `scripts/security/`, `.pre-commit-config.yaml`, and `.github/workflows/security.yml`.
