use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use base64::Engine;
use serde_json::{json, Value};
use std::env;
use std::fs;
use std::io::{self, BufRead, BufReader, Write};
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const SERVER_NAME: &str = "mcp-server-filesystem-rust";
const SERVER_VERSION: &str = "0.1.0";
const DEFAULT_PROTOCOL_VERSION: &str = "2024-11-05";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum WireFormat {
    ContentLength,
    JsonLine,
}

fn main() {
    if let Err(err) = run() {
        eprintln!("fatal: {err}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let allowed_roots = parse_allowed_roots(env::args().skip(1))?;
    let server = Server::new(allowed_roots);

    // Match expected startup behavior of the reference filesystem MCP server.
    eprintln!("Secure MCP Filesystem Server running on stdio");

    let stdin = io::stdin();
    let mut reader = BufReader::new(stdin.lock());
    let stdout = io::stdout();
    let mut writer = stdout.lock();

    loop {
        let (message, wire_format) = match read_message(&mut reader) {
            Ok(Some(message_with_format)) => message_with_format,
            Ok(None) => break,
            Err(err) => {
                eprintln!("read error: {err}");
                break;
            }
        };

        for response in server.handle_messages(message) {
            write_message(&mut writer, &response, wire_format)
                .map_err(|err| format!("failed to write MCP response: {err}"))?;
        }
    }

    Ok(())
}

fn parse_allowed_roots<I>(args: I) -> Result<Vec<PathBuf>, String>
where
    I: IntoIterator<Item = String>,
{
    let mut roots = Vec::new();

    for arg in args {
        let abs = absolute_path(&arg)?;
        let canonical = fs::canonicalize(&abs)
            .map_err(|err| format!("failed to access allowed directory '{}': {err}", abs.display()))?;

        if !canonical.is_dir() {
            return Err(format!(
                "allowed path '{}' is not a directory",
                canonical.display()
            ));
        }

        roots.push(canonical);
    }

    roots.sort();
    roots.dedup();

    if roots.is_empty() {
        return Err(
            "usage: mcp-server-filesystem-rust <allowed_directory> [additional_allowed_directories...]"
                .to_string(),
        );
    }

    Ok(roots)
}

#[derive(Debug)]
struct RpcFault {
    code: i64,
    message: String,
}

impl RpcFault {
    fn invalid_params(message: impl Into<String>) -> Self {
        Self {
            code: -32602,
            message: message.into(),
        }
    }

    fn method_not_found(message: impl Into<String>) -> Self {
        Self {
            code: -32601,
            message: message.into(),
        }
    }
}

struct Server {
    allowed_roots: Vec<PathBuf>,
}

impl Server {
    fn new(allowed_roots: Vec<PathBuf>) -> Self {
        Self { allowed_roots }
    }

    fn handle_messages(&self, message: Value) -> Vec<Value> {
        match message {
            Value::Array(messages) => messages
                .into_iter()
                .filter_map(|entry| self.handle_message(entry))
                .collect(),
            single => self.handle_message(single).into_iter().collect(),
        }
    }

    fn handle_message(&self, message: Value) -> Option<Value> {
        let method = message.get("method")?.as_str()?;
        let id = message.get("id").cloned();
        let params = message.get("params").cloned().unwrap_or_else(|| json!({}));

        let id = match id {
            Some(id) => id,
            None => {
                // Notifications do not require responses.
                return None;
            }
        };

        Some(match self.handle_request(method, &params) {
            Ok(result) => rpc_result(id, result),
            Err(fault) => rpc_error(id, fault.code, &fault.message),
        })
    }

    fn handle_request(&self, method: &str, params: &Value) -> Result<Value, RpcFault> {
        match method {
            "initialize" => Ok(self.handle_initialize(params)),
            "ping" => Ok(json!({})),
            "tools/list" => Ok(json!({ "tools": self.tool_definitions() })),
            "tools/call" => self.handle_tool_call(params),
            _ => Err(RpcFault::method_not_found(format!(
                "method not found: {method}"
            ))),
        }
    }

    fn handle_initialize(&self, params: &Value) -> Value {
        let protocol_version = params
            .get("protocolVersion")
            .and_then(Value::as_str)
            .unwrap_or(DEFAULT_PROTOCOL_VERSION);

        json!({
            "protocolVersion": protocol_version,
            "capabilities": {
                "tools": {
                    "listChanged": false
                }
            },
            "serverInfo": {
                "name": SERVER_NAME,
                "version": SERVER_VERSION
            }
        })
    }

    fn tool_definitions(&self) -> Vec<Value> {
        vec![
            tool_definition(
                "create_directory",
                "Create a new directory or ensure a directory exists. Can create multiple nested directories in one operation.",
                json!({
                    "type": "object",
                    "properties": {
                        "path": { "type": "string" }
                    },
                    "required": ["path"],
                    "additionalProperties": false
                }),
            ),
            tool_definition(
                "directory_tree",
                "Get a recursive tree view of files and directories as a JSON structure.",
                json!({
                    "type": "object",
                    "properties": {
                        "path": { "type": "string" }
                    },
                    "required": ["path"],
                    "additionalProperties": false
                }),
            ),
            tool_definition(
                "edit_file",
                "Make line-based edits to a text file. Each edit replaces exact text sequences with new content.",
                json!({
                    "type": "object",
                    "properties": {
                        "path": { "type": "string" },
                        "dryRun": { "type": "boolean" },
                        "edits": {
                            "type": "array",
                            "items": {
                                "type": "object",
                                "properties": {
                                    "oldText": { "type": "string" },
                                    "newText": { "type": "string" }
                                },
                                "required": ["oldText", "newText"],
                                "additionalProperties": false
                            }
                        }
                    },
                    "required": ["path", "edits"],
                    "additionalProperties": false
                }),
            ),
            tool_definition(
                "get_file_info",
                "Retrieve detailed metadata about a file or directory.",
                json!({
                    "type": "object",
                    "properties": {
                        "path": { "type": "string" }
                    },
                    "required": ["path"],
                    "additionalProperties": false
                }),
            ),
            tool_definition(
                "list_allowed_directories",
                "Returns the list of directories that this server is allowed to access.",
                json!({
                    "type": "object",
                    "properties": {},
                    "additionalProperties": false
                }),
            ),
            tool_definition(
                "list_directory",
                "Get a detailed listing of all files and directories in a specified path.",
                json!({
                    "type": "object",
                    "properties": {
                        "path": { "type": "string" }
                    },
                    "required": ["path"],
                    "additionalProperties": false
                }),
            ),
            tool_definition(
                "list_directory_with_sizes",
                "Get a detailed listing of all files and directories in a specified path, including sizes.",
                json!({
                    "type": "object",
                    "properties": {
                        "path": { "type": "string" },
                        "sortBy": { "type": "string", "enum": ["name", "size"] }
                    },
                    "required": ["path"],
                    "additionalProperties": false
                }),
            ),
            tool_definition(
                "move_file",
                "Move or rename files and directories.",
                json!({
                    "type": "object",
                    "properties": {
                        "source": { "type": "string" },
                        "destination": { "type": "string" }
                    },
                    "required": ["source", "destination"],
                    "additionalProperties": false
                }),
            ),
            tool_definition(
                "read_file",
                "Read the complete contents of a file as text. Deprecated: use read_text_file instead.",
                json!({
                    "type": "object",
                    "properties": {
                        "path": { "type": "string" },
                        "head": { "type": "integer", "minimum": 0 },
                        "tail": { "type": "integer", "minimum": 0 }
                    },
                    "required": ["path"],
                    "additionalProperties": false
                }),
            ),
            tool_definition(
                "read_media_file",
                "Read an image or audio file. Returns base64 data and MIME type.",
                json!({
                    "type": "object",
                    "properties": {
                        "path": { "type": "string" }
                    },
                    "required": ["path"],
                    "additionalProperties": false
                }),
            ),
            tool_definition(
                "read_multiple_files",
                "Read multiple files simultaneously.",
                json!({
                    "type": "object",
                    "properties": {
                        "paths": {
                            "type": "array",
                            "items": { "type": "string" }
                        }
                    },
                    "required": ["paths"],
                    "additionalProperties": false
                }),
            ),
            tool_definition(
                "read_text_file",
                "Read the complete contents of a file from the file system as text.",
                json!({
                    "type": "object",
                    "properties": {
                        "path": { "type": "string" },
                        "head": { "type": "integer", "minimum": 0 },
                        "tail": { "type": "integer", "minimum": 0 }
                    },
                    "required": ["path"],
                    "additionalProperties": false
                }),
            ),
            tool_definition(
                "search_files",
                "Recursively search for files and directories matching a pattern.",
                json!({
                    "type": "object",
                    "properties": {
                        "path": { "type": "string" },
                        "pattern": { "type": "string" },
                        "excludePatterns": {
                            "type": "array",
                            "items": { "type": "string" }
                        }
                    },
                    "required": ["path", "pattern"],
                    "additionalProperties": false
                }),
            ),
            tool_definition(
                "write_file",
                "Create a new file or overwrite an existing file with new content.",
                json!({
                    "type": "object",
                    "properties": {
                        "path": { "type": "string" },
                        "content": { "type": "string" }
                    },
                    "required": ["path", "content"],
                    "additionalProperties": false
                }),
            ),
        ]
    }

    fn handle_tool_call(&self, params: &Value) -> Result<Value, RpcFault> {
        let name = params
            .get("name")
            .and_then(Value::as_str)
            .ok_or_else(|| RpcFault::invalid_params("tools/call requires a string 'name'"))?;

        let arguments = params.get("arguments").cloned().unwrap_or_else(|| json!({}));

        let tool_result = match name {
            "create_directory" => self.tool_create_directory(&arguments),
            "directory_tree" => self.tool_directory_tree(&arguments),
            "edit_file" => self.tool_edit_file(&arguments),
            "get_file_info" => self.tool_get_file_info(&arguments),
            "list_allowed_directories" => self.tool_list_allowed_directories(&arguments),
            "list_directory" => self.tool_list_directory(&arguments),
            "list_directory_with_sizes" => self.tool_list_directory_with_sizes(&arguments),
            "move_file" => self.tool_move_file(&arguments),
            "read_file" => self.tool_read_file(&arguments),
            "read_media_file" => self.tool_read_media_file(&arguments),
            "read_multiple_files" => self.tool_read_multiple_files(&arguments),
            "read_text_file" => self.tool_read_text_file(&arguments),
            "search_files" => self.tool_search_files(&arguments),
            "write_file" => self.tool_write_file(&arguments),
            _ => {
                return Ok(tool_error_result(&format!(
                    "unknown tool '{name}'"
                )));
            }
        };

        Ok(match tool_result {
            Ok(payload) => tool_success_result(payload),
            Err(err) => tool_error_result(&err),
        })
    }

    fn tool_create_directory(&self, args: &Value) -> Result<Value, String> {
        let path = require_string_arg(args, "path")?;
        let target = self.resolve_path_for_create(&path)?;

        if target.exists() && !target.is_dir() {
            return Err(format!(
                "cannot create directory: '{}' already exists and is not a directory",
                target.display()
            ));
        }

        fs::create_dir_all(&target)
            .map_err(|err| format!("failed to create directory '{}': {err}", target.display()))?;

        Ok(json!({
            "path": path_to_string(&target),
            "created": true
        }))
    }

    fn tool_directory_tree(&self, args: &Value) -> Result<Value, String> {
        let path = require_string_arg(args, "path")?;
        let root = self.resolve_existing_dir(&path)?;
        let tree = self.build_tree(&root)?;

        Ok(json!({
            "path": path_to_string(&root),
            "tree": tree
        }))
    }

    fn build_tree(&self, path: &Path) -> Result<Value, String> {
        let metadata = fs::symlink_metadata(path)
            .map_err(|err| format!("failed to read metadata '{}': {err}", path.display()))?;

        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_else(|| path_to_string(path));

        let file_type = metadata.file_type();

        if file_type.is_symlink() {
            return Ok(json!({
                "name": name,
                "type": "symlink"
            }));
        }

        if file_type.is_file() {
            return Ok(json!({
                "name": name,
                "type": "file"
            }));
        }

        if file_type.is_dir() {
            let mut children = Vec::new();
            for entry in fs::read_dir(path)
                .map_err(|err| format!("failed to list directory '{}': {err}", path.display()))?
            {
                let entry = entry
                    .map_err(|err| format!("failed to read directory entry in '{}': {err}", path.display()))?;
                children.push(self.build_tree(&entry.path())?);
            }

            children.sort_by(|a, b| {
                let a_name = a.get("name").and_then(Value::as_str).unwrap_or("");
                let b_name = b.get("name").and_then(Value::as_str).unwrap_or("");
                a_name.cmp(b_name)
            });

            return Ok(json!({
                "name": name,
                "type": "directory",
                "children": children
            }));
        }

        Ok(json!({
            "name": name,
            "type": "unknown"
        }))
    }

    fn tool_edit_file(&self, args: &Value) -> Result<Value, String> {
        let path = require_string_arg(args, "path")?;
        let dry_run = optional_bool_arg(args, "dryRun")?.unwrap_or(false);
        let edits = args
            .get("edits")
            .and_then(Value::as_array)
            .ok_or_else(|| "edit_file requires an 'edits' array".to_string())?;

        if edits.is_empty() {
            return Err("edit_file requires at least one edit entry".to_string());
        }

        let target = self.resolve_existing_file(&path)?;
        let mut content = fs::read_to_string(&target)
            .map_err(|err| format!("failed to read text file '{}': {err}", target.display()))?;

        let mut applied_edits = 0usize;

        for (idx, edit) in edits.iter().enumerate() {
            let old_text = edit
                .get("oldText")
                .and_then(Value::as_str)
                .ok_or_else(|| format!("edits[{idx}] missing string 'oldText'"))?;
            let new_text = edit
                .get("newText")
                .and_then(Value::as_str)
                .ok_or_else(|| format!("edits[{idx}] missing string 'newText'"))?;

            if old_text.is_empty() {
                return Err(format!("edits[{idx}] oldText cannot be empty"));
            }

            if let Some(position) = content.find(old_text) {
                let end = position + old_text.len();
                content.replace_range(position..end, new_text);
                applied_edits += 1;
            } else {
                return Err(format!(
                    "edits[{idx}] oldText was not found in file '{}'",
                    target.display()
                ));
            }
        }

        if !dry_run {
            fs::write(&target, content.as_bytes())
                .map_err(|err| format!("failed to write file '{}': {err}", target.display()))?;
        }

        Ok(json!({
            "path": path_to_string(&target),
            "dryRun": dry_run,
            "appliedEdits": applied_edits,
            "bytes": content.len()
        }))
    }

    fn tool_get_file_info(&self, args: &Value) -> Result<Value, String> {
        let path = require_string_arg(args, "path")?;
        let target = self.resolve_existing_path(&path)?;
        let metadata = fs::metadata(&target)
            .map_err(|err| format!("failed to read metadata '{}': {err}", target.display()))?;

        #[cfg(unix)]
        let mode = Some(metadata.permissions().mode());
        #[cfg(not(unix))]
        let mode: Option<u32> = None;

        let file_type = if metadata.is_dir() {
            "directory"
        } else if metadata.is_file() {
            "file"
        } else {
            "other"
        };

        Ok(json!({
            "path": path_to_string(&target),
            "type": file_type,
            "size": metadata.len(),
            "readonly": metadata.permissions().readonly(),
            "created": system_time_to_unix(metadata.created().ok()),
            "modified": system_time_to_unix(metadata.modified().ok()),
            "accessed": system_time_to_unix(metadata.accessed().ok()),
            "mode": mode
        }))
    }

    fn tool_list_allowed_directories(&self, args: &Value) -> Result<Value, String> {
        ensure_object_args(args)?;

        let directories = self
            .allowed_roots
            .iter()
            .map(|root| path_to_string(root))
            .collect::<Vec<_>>();

        Ok(json!({ "directories": directories }))
    }

    fn tool_list_directory(&self, args: &Value) -> Result<Value, String> {
        let path = require_string_arg(args, "path")?;
        let target = self.resolve_existing_dir(&path)?;

        let mut entries = Vec::new();
        for entry in fs::read_dir(&target)
            .map_err(|err| format!("failed to list directory '{}': {err}", target.display()))?
        {
            let entry =
                entry.map_err(|err| format!("failed to read entry in '{}': {err}", target.display()))?;
            let file_type = entry
                .file_type()
                .map_err(|err| format!("failed to read entry type: {err}"))?;

            let kind = if file_type.is_dir() {
                "directory"
            } else if file_type.is_file() {
                "file"
            } else if file_type.is_symlink() {
                "symlink"
            } else {
                "other"
            };

            entries.push(json!({
                "name": entry.file_name().to_string_lossy().to_string(),
                "type": kind
            }));
        }

        entries.sort_by(|a, b| {
            let a_name = a.get("name").and_then(Value::as_str).unwrap_or("");
            let b_name = b.get("name").and_then(Value::as_str).unwrap_or("");
            a_name.cmp(b_name)
        });

        Ok(json!({
            "path": path_to_string(&target),
            "entries": entries
        }))
    }

    fn tool_list_directory_with_sizes(&self, args: &Value) -> Result<Value, String> {
        let path = require_string_arg(args, "path")?;
        let sort_by = optional_string_arg(args, "sortBy")?.unwrap_or_else(|| "name".to_string());
        let target = self.resolve_existing_dir(&path)?;

        let mut entries = Vec::new();
        for entry in fs::read_dir(&target)
            .map_err(|err| format!("failed to list directory '{}': {err}", target.display()))?
        {
            let entry =
                entry.map_err(|err| format!("failed to read entry in '{}': {err}", target.display()))?;
            let entry_path = entry.path();
            let metadata = fs::metadata(&entry_path)
                .map_err(|err| format!("failed to read metadata '{}': {err}", entry_path.display()))?;

            let kind = if metadata.is_dir() {
                "directory"
            } else if metadata.is_file() {
                "file"
            } else {
                "other"
            };

            let size = if metadata.is_file() { metadata.len() } else { 0 };

            entries.push(json!({
                "name": entry.file_name().to_string_lossy().to_string(),
                "type": kind,
                "size": size
            }));
        }

        match sort_by.as_str() {
            "name" => entries.sort_by(|a, b| {
                let a_name = a.get("name").and_then(Value::as_str).unwrap_or("");
                let b_name = b.get("name").and_then(Value::as_str).unwrap_or("");
                a_name.cmp(b_name)
            }),
            "size" => entries.sort_by(|a, b| {
                let a_size = a.get("size").and_then(Value::as_u64).unwrap_or(0);
                let b_size = b.get("size").and_then(Value::as_u64).unwrap_or(0);
                b_size.cmp(&a_size)
            }),
            _ => {
                return Err("sortBy must be either 'name' or 'size'".to_string());
            }
        }

        Ok(json!({
            "path": path_to_string(&target),
            "sortBy": sort_by,
            "entries": entries
        }))
    }

    fn tool_move_file(&self, args: &Value) -> Result<Value, String> {
        let source = require_string_arg(args, "source")?;
        let destination = require_string_arg(args, "destination")?;

        let source_path = self.resolve_existing_path(&source)?;
        let destination_path = self.resolve_path_for_create(&destination)?;

        if destination_path.exists() {
            return Err(format!(
                "destination already exists: '{}'",
                destination_path.display()
            ));
        }

        let destination_parent = destination_path.parent().ok_or_else(|| {
            format!(
                "destination '{}' does not have a parent directory",
                destination_path.display()
            )
        })?;

        if !destination_parent.exists() {
            return Err(format!(
                "destination parent does not exist: '{}'",
                destination_parent.display()
            ));
        }

        fs::rename(&source_path, &destination_path).map_err(|err| {
            format!(
                "failed to move '{}' to '{}': {err}",
                source_path.display(),
                destination_path.display()
            )
        })?;

        Ok(json!({
            "source": path_to_string(&source_path),
            "destination": path_to_string(&destination_path),
            "moved": true
        }))
    }

    fn tool_read_file(&self, args: &Value) -> Result<Value, String> {
        let mut payload = self.tool_read_text_file(args)?;
        if let Some(object) = payload.as_object_mut() {
            object.insert("deprecated".to_string(), json!(true));
            object.insert("replacement".to_string(), json!("read_text_file"));
        }
        Ok(payload)
    }

    fn tool_read_media_file(&self, args: &Value) -> Result<Value, String> {
        let path = require_string_arg(args, "path")?;
        let target = self.resolve_existing_file(&path)?;

        let data = fs::read(&target)
            .map_err(|err| format!("failed to read media file '{}': {err}", target.display()))?;

        let mime_type = mime_guess::from_path(&target)
            .first_or_octet_stream()
            .to_string();

        Ok(json!({
            "path": path_to_string(&target),
            "mimeType": mime_type,
            "data": BASE64_STANDARD.encode(data)
        }))
    }

    fn tool_read_multiple_files(&self, args: &Value) -> Result<Value, String> {
        let paths = args
            .get("paths")
            .and_then(Value::as_array)
            .ok_or_else(|| "read_multiple_files requires a 'paths' array".to_string())?;

        let mut files = Vec::new();

        for value in paths {
            let path = value
                .as_str()
                .ok_or_else(|| "all values in 'paths' must be strings".to_string())?;

            match self.read_text_content(path, None, None) {
                Ok((resolved_path, content)) => files.push(json!({
                    "path": path_to_string(&resolved_path),
                    "content": content
                })),
                Err(err) => files.push(json!({
                    "path": path,
                    "error": err
                })),
            }
        }

        Ok(json!({ "files": files }))
    }

    fn tool_read_text_file(&self, args: &Value) -> Result<Value, String> {
        let path = require_string_arg(args, "path")?;
        let head = optional_usize_arg(args, "head")?;
        let tail = optional_usize_arg(args, "tail")?;

        let (resolved_path, content) = self.read_text_content(&path, head, tail)?;

        Ok(json!({
            "path": path_to_string(&resolved_path),
            "content": content
        }))
    }

    fn read_text_content(
        &self,
        path: &str,
        head: Option<usize>,
        tail: Option<usize>,
    ) -> Result<(PathBuf, String), String> {
        if head.is_some() && tail.is_some() {
            return Err("specify only one of 'head' or 'tail'".to_string());
        }

        let target = self.resolve_existing_file(path)?;
        let content = fs::read_to_string(&target)
            .map_err(|err| format!("failed to read text file '{}': {err}", target.display()))?;

        let selected = if let Some(limit) = head {
            content
                .lines()
                .take(limit)
                .collect::<Vec<_>>()
                .join("\n")
        } else if let Some(limit) = tail {
            let lines = content.lines().collect::<Vec<_>>();
            let start = lines.len().saturating_sub(limit);
            lines[start..].join("\n")
        } else {
            content
        };

        Ok((target, selected))
    }

    fn tool_search_files(&self, args: &Value) -> Result<Value, String> {
        let path = require_string_arg(args, "path")?;
        let pattern = require_string_arg(args, "pattern")?;
        let excludes = optional_string_array_arg(args, "excludePatterns")?.unwrap_or_default();

        if pattern.is_empty() {
            return Err("search pattern cannot be empty".to_string());
        }

        let root = self.resolve_existing_dir(&path)?;
        let needle = pattern.to_lowercase();
        let exclude_needles = excludes
            .iter()
            .map(|value| value.to_lowercase())
            .collect::<Vec<_>>();

        let mut queue = vec![root.clone()];
        let mut matches = Vec::new();

        while let Some(current) = queue.pop() {
            for entry in fs::read_dir(&current)
                .map_err(|err| format!("failed to traverse '{}': {err}", current.display()))?
            {
                let entry =
                    entry.map_err(|err| format!("failed to read entry in '{}': {err}", current.display()))?;
                let entry_path = entry.path();
                let entry_name = entry.file_name().to_string_lossy().to_string();
                let display = path_to_string(&entry_path);
                let display_lower = display.to_lowercase();

                if exclude_needles
                    .iter()
                    .any(|exclude| !exclude.is_empty() && display_lower.contains(exclude))
                {
                    continue;
                }

                if entry_name.to_lowercase().contains(&needle) {
                    matches.push(display.clone());
                }

                let file_type = entry
                    .file_type()
                    .map_err(|err| format!("failed to read file type '{}': {err}", entry_path.display()))?;

                if file_type.is_dir() {
                    queue.push(entry_path);
                }
            }
        }

        matches.sort();

        Ok(json!({
            "path": path_to_string(&root),
            "pattern": pattern,
            "matches": matches
        }))
    }

    fn tool_write_file(&self, args: &Value) -> Result<Value, String> {
        let path = require_string_arg(args, "path")?;
        let content = require_string_arg(args, "content")?;
        let target = self.resolve_path_for_create(&path)?;

        if target.exists() && target.is_dir() {
            return Err(format!(
                "cannot write file: '{}' is a directory",
                target.display()
            ));
        }

        let parent = target.parent().ok_or_else(|| {
            format!(
                "path '{}' does not have a parent directory",
                target.display()
            )
        })?;

        if !parent.exists() {
            return Err(format!(
                "parent directory does not exist: '{}'",
                parent.display()
            ));
        }

        fs::write(&target, content.as_bytes())
            .map_err(|err| format!("failed to write file '{}': {err}", target.display()))?;

        Ok(json!({
            "path": path_to_string(&target),
            "bytesWritten": content.len()
        }))
    }

    fn resolve_existing_path(&self, raw_path: &str) -> Result<PathBuf, String> {
        let absolute = absolute_path(raw_path)?;
        let canonical = fs::canonicalize(&absolute)
            .map_err(|err| format!("failed to resolve path '{}': {err}", absolute.display()))?;

        self.ensure_allowed(&canonical)?;
        Ok(canonical)
    }

    fn resolve_existing_file(&self, raw_path: &str) -> Result<PathBuf, String> {
        let path = self.resolve_existing_path(raw_path)?;
        if !path.is_file() {
            return Err(format!("'{}' is not a file", path.display()));
        }
        Ok(path)
    }

    fn resolve_existing_dir(&self, raw_path: &str) -> Result<PathBuf, String> {
        let path = self.resolve_existing_path(raw_path)?;
        if !path.is_dir() {
            return Err(format!("'{}' is not a directory", path.display()));
        }
        Ok(path)
    }

    fn resolve_path_for_create(&self, raw_path: &str) -> Result<PathBuf, String> {
        let absolute = absolute_path(raw_path)?;

        if absolute.exists() {
            let canonical = fs::canonicalize(&absolute)
                .map_err(|err| format!("failed to resolve path '{}': {err}", absolute.display()))?;
            self.ensure_allowed(&canonical)?;
            return Ok(absolute);
        }

        let mut cursor = absolute.as_path();
        while !cursor.exists() {
            cursor = cursor.parent().ok_or_else(|| {
                format!(
                    "unable to determine existing parent for '{}'",
                    absolute.display()
                )
            })?;
        }

        if !cursor.is_dir() {
            return Err(format!(
                "existing ancestor '{}' is not a directory",
                cursor.display()
            ));
        }

        let canonical = fs::canonicalize(cursor)
            .map_err(|err| format!("failed to resolve ancestor '{}': {err}", cursor.display()))?;
        self.ensure_allowed(&canonical)?;

        Ok(absolute)
    }

    fn ensure_allowed(&self, path: &Path) -> Result<(), String> {
        if self.allowed_roots.iter().any(|root| path == root || path.starts_with(root)) {
            return Ok(());
        }

        let roots = self
            .allowed_roots
            .iter()
            .map(|root| path_to_string(root))
            .collect::<Vec<_>>()
            .join(", ");

        Err(format!(
            "path '{}' is outside allowed directories [{}]",
            path.display(),
            roots
        ))
    }
}

fn tool_definition(name: &str, description: &str, input_schema: Value) -> Value {
    json!({
        "name": name,
        "description": description,
        "inputSchema": input_schema
    })
}

fn require_string_arg(args: &Value, key: &str) -> Result<String, String> {
    let object = ensure_object_args(args)?;
    object
        .get(key)
        .and_then(Value::as_str)
        .map(|value| value.to_string())
        .ok_or_else(|| format!("missing string argument '{key}'"))
}

fn optional_string_arg(args: &Value, key: &str) -> Result<Option<String>, String> {
    let object = ensure_object_args(args)?;
    match object.get(key) {
        Some(value) => value
            .as_str()
            .map(|value| Some(value.to_string()))
            .ok_or_else(|| format!("argument '{key}' must be a string")),
        None => Ok(None),
    }
}

fn optional_bool_arg(args: &Value, key: &str) -> Result<Option<bool>, String> {
    let object = ensure_object_args(args)?;
    match object.get(key) {
        Some(value) => value
            .as_bool()
            .map(Some)
            .ok_or_else(|| format!("argument '{key}' must be a boolean")),
        None => Ok(None),
    }
}

fn optional_usize_arg(args: &Value, key: &str) -> Result<Option<usize>, String> {
    let object = ensure_object_args(args)?;
    match object.get(key) {
        Some(value) => {
            let number = value
                .as_u64()
                .ok_or_else(|| format!("argument '{key}' must be a non-negative integer"))?;
            usize::try_from(number)
                .map(Some)
                .map_err(|_| format!("argument '{key}' is too large"))
        }
        None => Ok(None),
    }
}

fn optional_string_array_arg(args: &Value, key: &str) -> Result<Option<Vec<String>>, String> {
    let object = ensure_object_args(args)?;
    match object.get(key) {
        Some(value) => {
            let array = value
                .as_array()
                .ok_or_else(|| format!("argument '{key}' must be an array of strings"))?;
            let mut parsed = Vec::with_capacity(array.len());
            for (index, item) in array.iter().enumerate() {
                let item = item
                    .as_str()
                    .ok_or_else(|| format!("argument '{key}[{index}]' must be a string"))?;
                parsed.push(item.to_string());
            }
            Ok(Some(parsed))
        }
        None => Ok(None),
    }
}

fn ensure_object_args(args: &Value) -> Result<&serde_json::Map<String, Value>, String> {
    args.as_object()
        .ok_or_else(|| "tool arguments must be a JSON object".to_string())
}

fn absolute_path(raw_path: &str) -> Result<PathBuf, String> {
    let path = PathBuf::from(raw_path);
    if path.is_absolute() {
        Ok(path)
    } else {
        env::current_dir()
            .map(|cwd| cwd.join(path))
            .map_err(|err| format!("failed to determine current directory: {err}"))
    }
}

fn path_to_string(path: &Path) -> String {
    path.to_string_lossy().to_string()
}

fn system_time_to_unix(time: Option<SystemTime>) -> Option<u64> {
    time.and_then(|time| time.duration_since(UNIX_EPOCH).ok().map(|duration| duration.as_secs()))
}

fn tool_success_result(payload: Value) -> Value {
    let text = serde_json::to_string_pretty(&payload).unwrap_or_else(|_| payload.to_string());
    json!({
        "content": [
            {
                "type": "text",
                "text": text
            }
        ],
        "structuredContent": payload
    })
}

fn tool_error_result(message: &str) -> Value {
    json!({
        "isError": true,
        "content": [
            {
                "type": "text",
                "text": message
            }
        ]
    })
}

fn rpc_result(id: Value, result: Value) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "result": result
    })
}

fn rpc_error(id: Value, code: i64, message: &str) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": {
            "code": code,
            "message": message
        }
    })
}

fn read_message<R: BufRead>(reader: &mut R) -> Result<Option<(Value, WireFormat)>, String> {
    let mut first_line = String::new();
    let mut bytes_read = reader
        .read_line(&mut first_line)
        .map_err(|err| format!("failed to read message header: {err}"))?;

    while bytes_read > 0 && (first_line == "\r\n" || first_line == "\n") {
        first_line.clear();
        bytes_read = reader
            .read_line(&mut first_line)
            .map_err(|err| format!("failed to read message header: {err}"))?;
    }

    if bytes_read == 0 {
        return Ok(None);
    }

    let trimmed_first = first_line.trim_end_matches(&['\r', '\n'][..]);

    if is_json_line(trimmed_first) {
        let message: Value = serde_json::from_str(trimmed_first)
            .map_err(|err| format!("failed to parse newline JSON-RPC body: {err}"))?;
        return Ok(Some((message, WireFormat::JsonLine)));
    }

    let mut content_length: Option<usize> = None;
    parse_header_line(trimmed_first, &mut content_length)?;

    loop {
        let mut line = String::new();
        let bytes_read = reader
            .read_line(&mut line)
            .map_err(|err| format!("failed to read message header: {err}"))?;

        if bytes_read == 0 {
            return Err("unexpected EOF while reading message header".to_string());
        }

        if line == "\r\n" || line == "\n" {
            break;
        }

        parse_header_line(line.trim_end_matches(&['\r', '\n'][..]), &mut content_length)?;
    }

    let content_length = content_length.ok_or_else(|| "missing Content-Length header".to_string())?;

    let mut body = vec![0_u8; content_length];
    reader
        .read_exact(&mut body)
        .map_err(|err| format!("failed to read message body: {err}"))?;

    let message: Value = serde_json::from_slice(&body)
        .map_err(|err| format!("failed to parse JSON-RPC body: {err}"))?;

    Ok(Some((message, WireFormat::ContentLength)))
}

fn parse_header_line(line: &str, content_length: &mut Option<usize>) -> Result<(), String> {
    if let Some((name, value)) = line.split_once(':') {
        if name.eq_ignore_ascii_case("Content-Length") {
            let parsed = value.trim().parse::<usize>().map_err(|_| {
                format!("invalid Content-Length value '{}': expected integer", value.trim())
            })?;
            *content_length = Some(parsed);
        }
    }
    Ok(())
}

fn is_json_line(line: &str) -> bool {
    let trimmed = line.trim_start();
    trimmed.starts_with('{') || trimmed.starts_with('[')
}

fn write_message<W: Write>(
    writer: &mut W,
    message: &Value,
    wire_format: WireFormat,
) -> io::Result<()> {
    match wire_format {
        WireFormat::ContentLength => {
            let body = serde_json::to_vec(message)
                .map_err(|err| io::Error::new(io::ErrorKind::Other, format!("json error: {err}")))?;
            write!(writer, "Content-Length: {}\r\n\r\n", body.len())?;
            writer.write_all(&body)?;
            writer.flush()
        }
        WireFormat::JsonLine => {
            serde_json::to_writer(&mut *writer, message)
                .map_err(|err| io::Error::new(io::ErrorKind::Other, format!("json error: {err}")))?;
            writer.write_all(b"\n")?;
            writer.flush()
        }
    }
}
