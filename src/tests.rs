use super::*;
use std::fs;
use std::io::Cursor;
use tempfile::TempDir;

fn server_with_root() -> (Server, TempDir) {
    let root = TempDir::new().unwrap();
    let roots = parse_allowed_roots([path_to_string(root.path())]).unwrap();
    (Server::new(roots), root)
}

#[test]
fn file_tools_preserve_text_edit_and_move_behavior() {
    let (server, root) = server_with_root();
    let directory = root.path().join("notes");
    let original = directory.join("original.txt");
    let moved = directory.join("moved.txt");

    server
        .tool_create_directory(&json!({"path": directory}))
        .unwrap();
    server
        .tool_write_file(&json!({
            "path": original,
            "content": "first\r\nsecond\r\n"
        }))
        .unwrap();
    let tail = server
        .tool_read_text_file(&json!({"path": original, "tail": 1}))
        .unwrap();
    assert_eq!(tail["content"], "second");
    server
        .tool_edit_file(&json!({
            "path": original,
            "edits": [{"oldText": "second", "newText": "updated"}]
        }))
        .unwrap();
    server
        .tool_move_file(&json!({"source": original, "destination": moved}))
        .unwrap();

    assert!(!original.exists());
    assert_eq!(fs::read_to_string(moved).unwrap(), "first\r\nupdated\r\n");
}

#[test]
fn moves_keep_an_existing_destination() {
    let (server, root) = server_with_root();
    let original = root.path().join("original.txt");
    let destination = root.path().join("destination.txt");
    fs::write(&original, "original").unwrap();
    fs::write(&destination, "destination").unwrap();

    let result = server.tool_move_file(&json!({"source": original, "destination": destination}));
    assert!(result.unwrap_err().contains("destination already exists"));
    assert_eq!(fs::read_to_string(original).unwrap(), "original");
    assert_eq!(fs::read_to_string(destination).unwrap(), "destination");
}

#[test]
fn choose_the_most_specific_configured_root() {
    let root = TempDir::new().unwrap();
    let nested = root.path().join("nested");
    fs::create_dir(&nested).unwrap();
    let roots =
        parse_allowed_roots([path_to_string(root.path()), path_to_string(&nested)]).unwrap();
    let server = Server::new(roots);
    let resolved = server
        .resolve_path(&path_to_string(&nested.join("file.txt")))
        .unwrap();
    assert_eq!(resolved.relative, Path::new("file.txt"));
    assert!(server
        .resolve_path(&path_to_string(root.path().parent().unwrap()))
        .is_err());
}

#[cfg(unix)]
#[test]
fn directory_listing_describes_links_as_links() {
    let (server, root) = server_with_root();
    fs::write(root.path().join("note.txt"), "hello").unwrap();
    std::os::unix::fs::symlink("note.txt", root.path().join("link.txt")).unwrap();

    let result = server
        .tool_list_directory_with_sizes(&json!({"path": root.path()}))
        .unwrap();
    assert_eq!(
        result["entries"],
        json!([
            {"name": "link.txt", "type": "symlink", "size": 0},
            {"name": "note.txt", "type": "file", "size": 5}
        ])
    );
}

#[test]
fn file_reads_respect_the_byte_budget() {
    let (server, root) = server_with_root();
    let file = root.path().join("note.txt");
    fs::write(&file, "hello").unwrap();
    let path = path_to_string(&file);
    assert_eq!(
        server.read_text_content(&path, None, None, 5).unwrap().1,
        "hello"
    );
    assert!(server.read_text_content(&path, None, None, 4).is_err());
}

#[test]
fn directory_tree_stops_at_the_depth_limit() {
    let (server, root) = server_with_root();
    let mut directory = root.path().to_owned();
    for _ in 0..MAX_DIRECTORY_DEPTH {
        directory.push("child");
        fs::create_dir(&directory).unwrap();
    }
    let args = json!({"path": root.path()});
    assert!(server.tool_directory_tree(&args).is_ok());
    fs::create_dir(directory.join("child")).unwrap();
    assert!(server
        .tool_directory_tree(&args)
        .unwrap_err()
        .contains("depth limit"));
}

#[test]
fn directory_entry_budget_stops_at_the_limit() {
    let mut count = filesystem::MAX_DIRECTORY_ENTRIES - 1;
    assert!(visit_entry(&mut count).is_ok());
    assert!(visit_entry(&mut count).is_err());
}

#[test]
fn both_stdio_message_formats_remain_supported() {
    let payload = r#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#;
    let mut input = Cursor::new(format!("{payload}\n"));
    let (json_line, format) = read_message(&mut input).unwrap().unwrap();
    assert_eq!(format, WireFormat::JsonLine);

    let mut input = Cursor::new(format!(
        "Content-Length: {}\r\n\r\n{payload}",
        payload.len()
    ));
    let (framed, format) = read_message(&mut input).unwrap().unwrap();
    assert_eq!(format, WireFormat::ContentLength);
    assert_eq!(framed, json_line);
}

#[test]
fn a_line_read_consumes_at_most_one_byte_beyond_the_limit() {
    let mut input = Cursor::new(b"0123456789\n");
    let mut line = String::new();
    assert!(read_bounded_line(&mut input, &mut line, 4).is_err());
    assert_eq!(input.position(), 5);
}

#[test]
fn an_oversized_batch_is_rejected_as_a_single_request() {
    let server = Server::new(Vec::new());
    let batch = Value::Array(vec![
        json!({"id": 1, "method": "ping"});
        MAX_BATCH_MESSAGES + 1
    ]);
    let responses: Vec<_> = server.handle_messages(batch).collect();
    assert_eq!(responses.len(), 1);
    assert_eq!(responses[0]["error"]["code"], -32600);
}
