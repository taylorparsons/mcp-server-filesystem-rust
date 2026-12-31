use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use base64::Engine;
use cap_fs_ext::DirExt;
use cap_std::fs::Dir;
#[cfg(unix)]
use cap_std::fs::PermissionsExt;
use filesystem::{
    read_bounded, visit_entry, AllowedRoot, RootedPath, MAX_DIRECTORY_DEPTH, MAX_FILE_BYTES,
    MAX_PATH_BYTES,
};
use serde_json::{json, Value};
use std::env;
use std::io::{self, BufRead, BufReader, Read, Seek, Write};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

mod filesystem;
#[cfg(test)]
mod tests;

const SERVER_NAME: &str = "mcp-server-filesystem-rust";
const SERVER_VERSION: &str = "0.1.0";
const DEFAULT_PROTOCOL_VERSION: &str = "2024-11-05";
const MAX_MESSAGE_BYTES: usize = 2 * 1024 * 1024;
const MAX_HEADER_BYTES: usize = 16 * 1024;
const MAX_BATCH_MESSAGES: usize = 32;
const MAX_FILE_ARGUMENTS: usize = 128;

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

fn parse_allowed_roots<I>(args: I) -> Result<Vec<AllowedRoot>, String>
where
    I: IntoIterator<Item = String>,
{
    let mut roots = Vec::new();

    for arg in args {
        let abs = absolute_path(&arg)?;
        let root = AllowedRoot::open(abs.clone()).map_err(|err| {
            format!(
                "failed to access allowed directory '{}': {err}",
                abs.display()
            )
        })?;

        roots.push(root);
    }

    roots.sort_by(|left, right| left.path.cmp(&right.path));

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
    allowed_roots: Vec<AllowedRoot>,
}

impl Server {
    fn new(allowed_roots: Vec<AllowedRoot>) -> Self {
        Self { allowed_roots }
    }

    fn handle_messages(&self, message: Value) -> impl Iterator<Item = Value> + '_ {
        let (error, messages) = match message {
            Value::Array(messages) if messages.len() > MAX_BATCH_MESSAGES => {
                let error = rpc_error(Value::Null, -32600, "batch exceeds the request limit");
                (Some(error), Vec::new())
            }
            Value::Array(messages) => (None, messages),
            single => (None, vec![single]),
        };
        error.into_iter().chain(
            messages
                .into_iter()
                .filter_map(|entry| self.handle_message(entry)),
        )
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

        let arguments = params
            .get("arguments")
            .cloned()
            .unwrap_or_else(|| json!({}));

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
                return Ok(tool_error_result(&format!("unknown tool '{name}'")));
            }
        };

        Ok(match tool_result {
            Ok(payload) => tool_success_result(payload),
            Err(err) => tool_error_result(&err),
        })
    }

    fn tool_create_directory(&self, args: &Value) -> Result<Value, String> {
        let path = require_string_arg(args, "path")?;
        let target = self.resolve_path(&path)?;
        if target.relative.components().count() > MAX_DIRECTORY_DEPTH {
            return Err("directory path exceeds the creation depth limit".to_string());
        }

        target
            .directory
            .create_dir_all(&target.relative)
            .map_err(|err| {
                format!(
                    "failed to create directory '{}': {err}",
                    target.path.display()
                )
            })?;

        Ok(json!({
            "path": path_to_string(&target.path),
            "created": true
        }))
    }

    fn tool_directory_tree(&self, args: &Value) -> Result<Value, String> {
        let path = require_string_arg(args, "path")?;
        let root = self.resolve_path(&path)?;
        let directory = root
            .open_dir()
            .map_err(|err| format!("failed to open directory '{}': {err}", root.path.display()))?;
        let name = root.path.file_name().unwrap_or(root.path.as_os_str());
        let mut visited = 0;
        let tree = Self::build_tree(&directory, name.to_string_lossy().as_ref(), 0, &mut visited)?;

        Ok(json!({
            "path": path_to_string(&root.path),
            "tree": tree
        }))
    }

    fn build_tree(
        directory: &Dir,
        name: &str,
        depth: usize,
        visited: &mut usize,
    ) -> Result<Value, String> {
        if depth > MAX_DIRECTORY_DEPTH {
            return Err("directory tree exceeds the depth limit".to_string());
        }

        let mut children = Vec::new();
        for entry in directory
            .entries()
            .map_err(|err| format!("failed to list directory: {err}"))?
        {
            visit_entry(visited)?;
            let entry = entry.map_err(|err| format!("failed to read directory entry: {err}"))?;
            let entry_name = entry.file_name();
            let label = entry_name.to_string_lossy();
            let file_type = entry
                .file_type()
                .map_err(|err| format!("failed to read entry type: {err}"))?;
            if file_type.is_dir() {
                let child = directory
                    .open_dir_nofollow(&entry_name)
                    .map_err(|err| format!("failed to open child directory '{label}': {err}"))?;
                children.push(Self::build_tree(&child, &label, depth + 1, visited)?);
            } else {
                children.push(json!({ "name": label, "type": file_type_name(file_type) }));
            }
        }

        sort_entries_by_name(&mut children);
        Ok(json!({ "name": name, "type": "directory", "children": children }))
    }

    fn tool_edit_file(&self, args: &Value) -> Result<Value, String> {
        let path = require_string_arg(args, "path")?;
        let dry_run = optional_bool_arg(args, "dryRun")?.unwrap_or(false);
        let edits = args
            .get("edits")
            .and_then(Value::as_array)
            .ok_or_else(|| "edit_file requires an 'edits' array".to_string())?;

        if edits.is_empty() || edits.len() > MAX_FILE_ARGUMENTS {
            return Err(format!(
                "edit_file requires between 1 and {MAX_FILE_ARGUMENTS} edits"
            ));
        }

        let target = self.resolve_path(&path)?;
        let mut file = target.open_file(true, !dry_run, false).map_err(|err| {
            format!(
                "failed to open text file '{}': {err}",
                target.path.display()
            )
        })?;
        let mut content = read_utf8(&file, MAX_FILE_BYTES).map_err(|err| {
            format!(
                "failed to read text file '{}': {err}",
                target.path.display()
            )
        })?;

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
                if content.len() - old_text.len() + new_text.len() > MAX_FILE_BYTES {
                    return Err("edited file exceeds the byte limit".to_string());
                }
                let end = position + old_text.len();
                content.replace_range(position..end, new_text);
                applied_edits += 1;
            } else {
                return Err(format!(
                    "edits[{idx}] oldText was not found in file '{}'",
                    target.path.display()
                ));
            }
        }

        if !dry_run {
            file.rewind()
                .and_then(|()| file.write_all(content.as_bytes()))
                .and_then(|()| file.set_len(content.len() as u64))
                .map_err(|err| {
                    format!("failed to write file '{}': {err}", target.path.display())
                })?;
        }

        Ok(json!({
            "path": path_to_string(&target.path),
            "dryRun": dry_run,
            "appliedEdits": applied_edits,
            "bytes": content.len()
        }))
    }

    fn tool_get_file_info(&self, args: &Value) -> Result<Value, String> {
        let path = require_string_arg(args, "path")?;
        let target = self.resolve_path(&path)?;
        let metadata = target
            .directory
            .symlink_metadata(&target.relative)
            .map_err(|err| format!("failed to read metadata '{}': {err}", target.path.display()))?;

        #[cfg(unix)]
        let mode = Some(metadata.permissions().mode());
        #[cfg(not(unix))]
        let mode: Option<u32> = None;

        Ok(json!({
            "path": path_to_string(&target.path),
            "type": file_type_name(metadata.file_type()),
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

        let mut directories = self
            .allowed_roots
            .iter()
            .map(|root| path_to_string(&root.path))
            .collect::<Vec<_>>();
        directories.dedup();

        Ok(json!({ "directories": directories }))
    }

    fn tool_list_directory(&self, args: &Value) -> Result<Value, String> {
        self.list_directory(args, false)
    }

    fn tool_list_directory_with_sizes(&self, args: &Value) -> Result<Value, String> {
        self.list_directory(args, true)
    }

    fn list_directory(&self, args: &Value, include_sizes: bool) -> Result<Value, String> {
        let path = require_string_arg(args, "path")?;
        let sort_by = if include_sizes {
            optional_string_arg(args, "sortBy")?.unwrap_or_else(|| "name".to_string())
        } else {
            "name".to_string()
        };
        if sort_by != "name" && sort_by != "size" {
            return Err("sortBy must be either 'name' or 'size'".to_string());
        }

        let target = self.resolve_path(&path)?;
        let directory = target.open_dir().map_err(|err| {
            format!(
                "failed to open directory '{}': {err}",
                target.path.display()
            )
        })?;

        let mut entries = Vec::new();
        let mut visited = 0;
        for entry in directory
            .entries()
            .map_err(|err| format!("failed to list directory: {err}"))?
        {
            visit_entry(&mut visited)?;
            let entry = entry.map_err(|err| format!("failed to read directory entry: {err}"))?;
            let name = entry.file_name();
            let metadata = directory
                .symlink_metadata(&name)
                .map_err(|err| format!("failed to read directory entry metadata: {err}"))?;
            let mut item = json!({
                "name": name.to_string_lossy(),
                "type": file_type_name(metadata.file_type())
            });
            if include_sizes {
                item["size"] = json!(if metadata.is_file() {
                    metadata.len()
                } else {
                    0
                });
            }
            entries.push(item);
        }

        if sort_by == "size" {
            entries.sort_by(|left, right| {
                right["size"]
                    .as_u64()
                    .cmp(&left["size"].as_u64())
                    .then_with(|| left["name"].as_str().cmp(&right["name"].as_str()))
            });
        } else {
            sort_entries_by_name(&mut entries);
        }

        let mut result = json!({ "path": path_to_string(&target.path), "entries": entries });
        if include_sizes {
            result["sortBy"] = json!(sort_by);
        }
        Ok(result)
    }

    fn tool_move_file(&self, args: &Value) -> Result<Value, String> {
        let source = self.resolve_path(&require_string_arg(args, "source")?)?;
        let destination = self.resolve_path(&require_string_arg(args, "destination")?)?;
        if source.relative == Path::new(".") || destination.relative == Path::new(".") {
            return Err("an allowed root cannot be moved or replaced".to_string());
        }

        source.rename_to(&destination).map_err(|err| {
            if err.kind() == io::ErrorKind::AlreadyExists {
                format!(
                    "destination already exists: '{}'",
                    destination.path.display()
                )
            } else {
                format!(
                    "failed to move '{}' to '{}': {err}",
                    source.path.display(),
                    destination.path.display()
                )
            }
        })?;

        Ok(json!({
            "source": path_to_string(&source.path),
            "destination": path_to_string(&destination.path),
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
        let target = self.resolve_path(&path)?;
        let data = target
            .open_file(true, false, false)
            .and_then(|file| read_bounded(&file, MAX_FILE_BYTES))
            .map_err(|err| {
                format!(
                    "failed to read media file '{}': {err}",
                    target.path.display()
                )
            })?;

        let mime_type = mime_guess::from_path(&target.path)
            .first_or_octet_stream()
            .to_string();

        Ok(json!({
            "path": path_to_string(&target.path),
            "mimeType": mime_type,
            "data": BASE64_STANDARD.encode(data)
        }))
    }

    fn tool_read_multiple_files(&self, args: &Value) -> Result<Value, String> {
        let paths = args
            .get("paths")
            .and_then(Value::as_array)
            .ok_or_else(|| "read_multiple_files requires a 'paths' array".to_string())?;

        if paths.len() > MAX_FILE_ARGUMENTS {
            return Err(format!(
                "read_multiple_files accepts at most {MAX_FILE_ARGUMENTS} paths"
            ));
        }

        let mut files = Vec::new();
        let mut remaining_bytes = MAX_FILE_BYTES;

        for value in paths {
            let path = value
                .as_str()
                .ok_or_else(|| "all values in 'paths' must be strings".to_string())?;

            match self.read_text_content(path, None, None, remaining_bytes) {
                Ok((resolved_path, content)) => {
                    remaining_bytes -= content.len();
                    files.push(json!({
                        "path": path_to_string(&resolved_path),
                        "content": content
                    }));
                }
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

        let (resolved_path, content) = self.read_text_content(&path, head, tail, MAX_FILE_BYTES)?;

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
        max_bytes: usize,
    ) -> Result<(PathBuf, String), String> {
        if head.is_some() && tail.is_some() {
            return Err("specify only one of 'head' or 'tail'".to_string());
        }

        let target = self.resolve_path(path)?;
        let content = target
            .open_file(true, false, false)
            .and_then(|file| read_utf8(&file, max_bytes))
            .map_err(|err| {
                format!(
                    "failed to read text file '{}': {err}",
                    target.path.display()
                )
            })?;

        let selected = if let Some(limit) = head {
            join_lines(content.lines().take(limit))
        } else if let Some(limit) = tail {
            let start = content.lines().count().saturating_sub(limit);
            join_lines(content.lines().skip(start))
        } else {
            content
        };

        Ok((target.path, selected))
    }

    fn tool_search_files(&self, args: &Value) -> Result<Value, String> {
        let path = require_string_arg(args, "path")?;
        let pattern = require_string_arg(args, "pattern")?;
        let excludes = optional_string_array_arg(args, "excludePatterns")?.unwrap_or_default();

        if pattern.is_empty() {
            return Err("search pattern cannot be empty".to_string());
        }
        if pattern.len() > MAX_PATH_BYTES
            || excludes.len() > MAX_FILE_ARGUMENTS
            || excludes
                .iter()
                .any(|pattern| pattern.len() > MAX_PATH_BYTES)
        {
            return Err("search patterns exceed the size or count limit".to_string());
        }

        let root = self.resolve_path(&path)?;
        let directory = root
            .open_dir()
            .map_err(|err| format!("failed to open directory '{}': {err}", root.path.display()))?;
        let mut search = Search {
            needle: pattern.to_lowercase(),
            excludes: excludes
                .into_iter()
                .filter(|value| !value.is_empty())
                .map(|value| value.to_lowercase())
                .collect(),
            visited: 0,
            result_bytes: 0,
            matches: Vec::new(),
        };
        search.walk(&directory, &root.path, 0)?;
        search.matches.sort();

        Ok(json!({
            "path": path_to_string(&root.path),
            "pattern": pattern,
            "matches": search.matches
        }))
    }

    fn tool_write_file(&self, args: &Value) -> Result<Value, String> {
        let path = require_string_arg(args, "path")?;
        let content = require_string_arg(args, "content")?;
        if content.len() > MAX_FILE_BYTES {
            return Err("file content exceeds the byte limit".to_string());
        }
        let target = self.resolve_path(&path)?;
        let mut file = target
            .open_file(false, true, true)
            .map_err(|err| format!("failed to open file '{}': {err}", target.path.display()))?;
        file.write_all(content.as_bytes())
            .and_then(|()| file.set_len(content.len() as u64))
            .map_err(|err| format!("failed to write file '{}': {err}", target.path.display()))?;

        Ok(json!({
            "path": path_to_string(&target.path),
            "bytesWritten": content.len()
        }))
    }

    fn resolve_path(&self, raw_path: &str) -> Result<RootedPath<'_>, String> {
        if raw_path.is_empty() {
            return Err("path cannot be empty".to_string());
        }
        RootedPath::resolve(&self.allowed_roots, &absolute_path(raw_path)?)
    }
}

struct Search {
    needle: String,
    excludes: Vec<String>,
    visited: usize,
    result_bytes: usize,
    matches: Vec<String>,
}

impl Search {
    fn walk(&mut self, directory: &Dir, path: &Path, depth: usize) -> Result<(), String> {
        if depth > MAX_DIRECTORY_DEPTH {
            return Err("search exceeds the directory depth limit".to_string());
        }

        for entry in directory
            .entries()
            .map_err(|err| format!("failed to search directory: {err}"))?
        {
            visit_entry(&mut self.visited)?;
            let entry = entry.map_err(|err| format!("failed to read directory entry: {err}"))?;
            let name = entry.file_name();
            let child_path = path.join(&name);
            let display = path_to_string(&child_path);
            let display_lower = display.to_lowercase();
            if self
                .excludes
                .iter()
                .any(|exclude| display_lower.contains(exclude))
            {
                continue;
            }
            if name.to_string_lossy().to_lowercase().contains(&self.needle) {
                self.result_bytes += display.len();
                if self.result_bytes > MAX_FILE_BYTES {
                    return Err("search results exceed the byte limit".to_string());
                }
                self.matches.push(display);
            }
            if entry
                .file_type()
                .map_err(|err| format!("failed to read entry type: {err}"))?
                .is_dir()
            {
                let child = directory
                    .open_dir_nofollow(&name)
                    .map_err(|err| format!("failed to open search directory: {err}"))?;
                self.walk(&child, &child_path, depth + 1)?;
            }
        }
        Ok(())
    }
}

fn file_type_name(file_type: cap_std::fs::FileType) -> &'static str {
    if file_type.is_symlink() {
        "symlink"
    } else if file_type.is_dir() {
        "directory"
    } else if file_type.is_file() {
        "file"
    } else {
        "other"
    }
}

fn sort_entries_by_name(entries: &mut [Value]) {
    entries.sort_by(|left, right| left["name"].as_str().cmp(&right["name"].as_str()));
}

fn read_utf8(file: &cap_std::fs::File, limit: usize) -> io::Result<String> {
    String::from_utf8(read_bounded(file, limit)?)
        .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))
}

fn join_lines<'a>(mut lines: impl Iterator<Item = &'a str>) -> String {
    let mut text = lines.next().unwrap_or_default().to_string();
    for line in lines {
        text.push('\n');
        text.push_str(line);
    }
    text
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

fn system_time_to_unix(time: Option<cap_std::time::SystemTime>) -> Option<u64> {
    let duration = time?.into_std().duration_since(UNIX_EPOCH).ok()?;
    Some(duration.as_secs())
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
    let mut header_remaining = MAX_HEADER_BYTES;
    let mut bytes_read = read_bounded_line(reader, &mut first_line, MAX_MESSAGE_BYTES + 2)?;

    while bytes_read > 0 && (first_line == "\r\n" || first_line == "\n") {
        header_remaining = header_remaining
            .checked_sub(bytes_read)
            .ok_or_else(|| "message header exceeds the byte limit".to_string())?;
        first_line.clear();
        bytes_read = read_bounded_line(reader, &mut first_line, MAX_MESSAGE_BYTES + 2)?;
    }

    if bytes_read == 0 {
        return Ok(None);
    }

    let trimmed_first = first_line.trim_end_matches(&['\r', '\n'][..]);

    if is_json_line(trimmed_first) {
        if trimmed_first.len() > MAX_MESSAGE_BYTES {
            return Err("newline JSON-RPC message exceeds the byte limit".to_string());
        }
        let message: Value = serde_json::from_str(trimmed_first)
            .map_err(|err| format!("failed to parse newline JSON-RPC body: {err}"))?;
        return Ok(Some((message, WireFormat::JsonLine)));
    }

    header_remaining = header_remaining
        .checked_sub(bytes_read)
        .ok_or_else(|| "message header exceeds the byte limit".to_string())?;
    let mut content_length: Option<usize> = None;
    parse_header_line(trimmed_first, &mut content_length)?;

    loop {
        let mut line = String::new();
        let bytes_read = read_bounded_line(reader, &mut line, header_remaining)?;
        header_remaining -= bytes_read;

        if bytes_read == 0 {
            return Err("unexpected EOF while reading message header".to_string());
        }

        if line == "\r\n" || line == "\n" {
            break;
        }

        parse_header_line(
            line.trim_end_matches(&['\r', '\n'][..]),
            &mut content_length,
        )?;
    }

    let content_length =
        content_length.ok_or_else(|| "missing Content-Length header".to_string())?;

    let mut body = vec![0_u8; content_length];
    reader
        .read_exact(&mut body)
        .map_err(|err| format!("failed to read message body: {err}"))?;

    let message: Value = serde_json::from_slice(&body)
        .map_err(|err| format!("failed to parse JSON-RPC body: {err}"))?;

    Ok(Some((message, WireFormat::ContentLength)))
}

fn read_bounded_line<R: BufRead>(
    reader: &mut R,
    line: &mut String,
    max_bytes: usize,
) -> Result<usize, String> {
    let bytes = reader
        .take(max_bytes as u64 + 1)
        .read_line(line)
        .map_err(|err| format!("failed to read message line: {err}"))?;
    if bytes > max_bytes {
        return Err("message line exceeds the byte limit".to_string());
    }
    Ok(bytes)
}

fn parse_header_line(line: &str, content_length: &mut Option<usize>) -> Result<(), String> {
    if let Some((name, value)) = line.split_once(':') {
        if name.eq_ignore_ascii_case("Content-Length") {
            if content_length.is_some() {
                return Err("duplicate Content-Length header".to_string());
            }
            let parsed = value
                .trim()
                .parse::<usize>()
                .map_err(|_| "invalid Content-Length value: expected integer".to_string())?;
            if parsed > MAX_MESSAGE_BYTES {
                return Err("Content-Length exceeds the message byte limit".to_string());
            }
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
                .map_err(|err| io::Error::other(format!("json error: {err}")))?;
            write!(writer, "Content-Length: {}\r\n\r\n", body.len())?;
            writer.write_all(&body)?;
            writer.flush()
        }
        WireFormat::JsonLine => {
            serde_json::to_writer(&mut *writer, message)
                .map_err(|err| io::Error::other(format!("json error: {err}")))?;
            writer.write_all(b"\n")?;
            writer.flush()
        }
    }
}
