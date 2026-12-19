use super::*;

fn call(s: &mut tools::Server, method: &str, params: Value) -> Value {
    handle(s, &json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params})).unwrap()
}

fn tool(s: &mut tools::Server, name: &str, args: Value) -> (String, bool, bool) {
    let r = call(s, "tools/call", json!({"name": name, "arguments": args}));
    let r = &r["result"];
    let c = r["content"].as_array().unwrap();
    let t = c.iter().filter_map(|c| c["text"].as_str()).collect::<Vec<_>>().join("\n");
    let image = c.iter().any(|c| c["type"] == "image" && c["data"].as_str().is_some_and(|d| d.starts_with("iVBOR")));
    (t, r["isError"].as_bool().unwrap_or(false), image)
}

fn sample(n: &str) -> String {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("samples").join(n).display().to_string()
}

#[test]
fn says_hello_and_lists_its_tools() {
    let mut s = tools::Server::new();
    let r = call(&mut s, "initialize", json!({"protocolVersion": "2025-03-26"}));
    assert_eq!(r["result"]["protocolVersion"], "2025-03-26");
    assert_eq!(r["result"]["serverInfo"]["name"], "ttukttak-clip");
    assert!(handle(&mut s, &json!({"jsonrpc": "2.0", "method": "notifications/initialized"})).is_none());
    let names: Vec<String> = call(&mut s, "tools/list", json!({}))["result"]["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap().to_string()).collect();
    for n in ["new_project", "edit", "undo", "render_frames", "export_video"] {
        assert!(names.iter().any(|x| x == n), "{n}");
    }
    assert_eq!(call(&mut s, "nope", json!({}))["error"]["code"], -32601);
}

#[test]
fn edits_looks_undoes_and_saves() {
    let mut s = tools::Server::new();
    let (t, err, _) = tool(&mut s, "new_project", json!({"shape": "세로", "quality": 720}));
    assert!(!err && t.contains("720x1280"), "{t}");
    let (_, err, _) = tool(&mut s, "render_frames", json!({}));
    assert!(err, "nothing to draw yet");
    let (t, err, _) = tool(&mut s, "edit", json!({"steps": [
        {"op": "add_media", "path": sample("testsrc.mp4"), "len": 2},
        {"op": "add_title", "text": "안녕", "at": 0, "len": 2, "preset": "자막", "y": 450}
    ]}));
    assert!(!err && t.contains("\"clip\""), "{t}");
    // A failing step changes nothing.
    let before = tool(&mut s, "project_info", json!({})).0;
    let (t, err, _) = tool(&mut s, "edit", json!({"steps": [{"op": "add_color", "len": 1}, {"op": "cut", "clip": 999, "at": 1}]}));
    assert!(err && t.contains("2번째"), "{t}");
    assert_eq!(tool(&mut s, "project_info", json!({})).0, before);
    // Steps sent as a string work too.
    let (t, err, _) = tool(&mut s, "edit", json!({"steps": "[{\"op\":\"cut_all\",\"at\":1}]"}));
    assert!(!err, "{t}");
    let (_, err, image) = tool(&mut s, "render_frames", json!({"count": 3, "width": 80}));
    assert!(!err && image);
    let (_, err, image) = tool(&mut s, "render_frames", json!({"times": [0.5]}));
    assert!(!err && image);
    let (t, _, _) = tool(&mut s, "undo", json!({}));
    assert!(t.contains("되돌렸습니다"), "{t}");
    assert_eq!(tool(&mut s, "project_info", json!({})).0, before);

    let dir = std::env::temp_dir().join(format!("ttclip-mcp-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let f = dir.join("p");
    let (t, err, _) = tool(&mut s, "save_project", json!({"path": f.to_str().unwrap()}));
    assert!(!err && dir.join("p.ttv").is_file(), "{t}");
    let mut s2 = tools::Server::new();
    let (t, err, _) = tool(&mut s2, "open_project", json!({"path": dir.join("p.ttv").to_str().unwrap()}));
    assert!(!err && t.contains("2.00초"), "{t}");
    let _ = std::fs::remove_dir_all(&dir);
}
