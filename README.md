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

Pass allowed directories as positional arguments, matching the existing `npx` command shape:

```bash
./target/release/mcp-server-filesystem-rust \
  /Volumes/T9/code \
  /Users/taylorparsons/.codex/skills \
  /Users/taylorparsons/Downloads \
  /Users/taylorparsons/Documents/taylor_resumes \
  /Users/taylorparsons/.codex/superpowers \
  /Volumes/T9/awesome_interview \
  /Volumes/T9/mb_planning
```

## Migration from Node package

Current command:

```bash
npx -y @modelcontextprotocol/server-filesystem \
  /Volumes/T9/code \
  /Users/taylorparsons/.codex/skills \
  /Users/taylorparsons/Downloads \
  /Users/taylorparsons/Documents/taylor_resumes \
  /Users/taylorparsons/.codex/superpowers \
  /Volumes/T9/awesome_interview \
  /Volumes/T9/mb_planning
```

Rust replacement command:

```bash
./target/release/mcp-server-filesystem-rust \
  /Volumes/T9/code \
  /Users/taylorparsons/.codex/skills \
  /Users/taylorparsons/Downloads \
  /Users/taylorparsons/Documents/taylor_resumes \
  /Users/taylorparsons/.codex/superpowers \
  /Volumes/T9/awesome_interview \
  /Volumes/T9/mb_planning
```

## Notes

- The server accepts both newline-delimited JSON-RPC and `Content-Length` framed JSON-RPC over stdio.
- Paths are validated against the configured allowed roots.
- `read_file` is kept as a compatibility alias for `read_text_file`.
