//! All transcripts are synthetic. Never query the developer's index.
use serde_json::{json, Value};
use std::{
    fs,
    io::Write,
    path::Path,
    process::{Command, Output, Stdio},
};

fn capture(root: &Path, args: &[&str], input: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_decided"))
        .current_dir(root)
        .args(["capture", "--stdin"])
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    if !input.is_empty() {
        child
            .stdin
            .take()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
    }
    child.wait_with_output().unwrap()
}

#[test]
fn preview_select_validate_and_recognise_existing() {
    let dir = std::env::temp_dir().join(format!("decided-capture-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let root = dir.canonicalize().unwrap();
    fs::create_dir(root.join("decisions")).unwrap();
    let data=json!({"hits":[
        {"workspace":root,"source_id":"local","conversation_id":8,"line_number":3,"content":"We decided to use SQLite.\nWe decided to use SQLite.\nWe decided to store password=hidden\nShould we use SQL?"},
        {"workspace":root.join("other"),"source_id":"local","content":"Always expose other workspaces"},
        {"workspace":root,"source_id":"remote","content":"Always expose remote sessions"}
    ]}).to_string();
    let preview = || {
        let out = capture(&root, &["--offline", "--json"], &data);
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        serde_json::from_slice::<Value>(&out.stdout).unwrap()
    };
    let report = preview();
    assert_eq!(report["schema_version"], 1);
    assert_eq!(report["candidates"].as_array().unwrap().len(), 1);
    let item = &report["candidates"][0];
    assert_eq!(item["text"], "We decided to use SQLite.");
    assert_eq!(item["occurrences"], 2);
    assert_eq!(item["message_index"], 3);
    assert_eq!(item["existing"], false);
    let args = ["--draft", item["id"].as_str().unwrap()];
    assert!(!capture(&root, &args, &data).status.success());
    fs::create_dir(root.join(".decided")).unwrap();
    fs::write(root.join(".decided/config.yaml"), "repository_key: DEMO\n").unwrap();
    let draft = capture(&root, &args, &data);
    assert!(
        draft.status.success(),
        "{}",
        String::from_utf8_lossy(&draft.stderr)
    );
    assert_eq!(fs::read_dir(root.join("decisions")).unwrap().count(), 0);
    let md = String::from_utf8(draft.stdout).unwrap();
    assert!(md.contains("id: DEMO-") && md.contains("## Status\n\nProposed"));
    assert!(!md.contains("hidden"));
    fs::write(root.join("decisions/test.md"), md).unwrap();
    let check = Command::new(env!("CARGO_BIN_EXE_decided"))
        .current_dir(&root)
        .args(["validate", "decisions"])
        .output()
        .unwrap();
    assert!(check.status.success(), "{check:?}");
    assert_eq!(preview()["candidates"][0]["existing"], true);
    assert!(!capture(&root, &args, &data).status.success());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn fails_closed_without_echoing_input() {
    let root = Path::new(".");
    for payload in [
        "private junk",
        r#"{"hits":[{"content":"private"}]}"#,
        r#"{"hits":[],"budget":{"timed_out":true}}"#,
    ] {
        let out = capture(root, &[], payload);
        assert_eq!(out.status.code(), Some(1));
        assert!(out.stdout.is_empty());
        assert!(!String::from_utf8_lossy(&out.stderr).contains("private"));
    }
    for args in [["--since", "10h"], ["--draft", "1"], ["--since", "30d"]] {
        assert_eq!(capture(root, &args, "").status.code(), Some(2));
    }
    assert!(capture(root, &[], r#"{"hits":[]}"#).status.success());
}

#[test]
fn agent_gets_scoped_context_and_import_checks_evidence() {
    let dir = std::env::temp_dir().join(format!("decided-agent-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let root = dir.canonicalize().unwrap();
    let hit = |line, text: &str| {
        json!({"workspace":root,"source_id":"local","conversation_id":9,
        "line_number":line,"content":text})
    };
    let mut remote = hit(4, "other machine");
    remote["source_id"] = json!("other");
    let mut foreign = hit(5, "other project");
    foreign["workspace"] = json!(root.join("elsewhere"));
    let data=json!({"hits":[hit(2,"C++ shipped in the next release."),hit(1,"Python was slow on the tablet."),
        hit(3,"password=hidden"),remote,foreign,hit(6,&"x".repeat(5000))]}).to_string();
    let out = capture(&root, &["--json"], &data);
    assert!(out.status.success());
    let packet: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(packet["mode"], "agent");
    assert_eq!(packet["omitted"], 4);
    let entries = packet["evidence"].as_array().unwrap();
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0]["message_index"], 1);
    let offline = capture(&root, &["--offline", "--json"], &data);
    assert_eq!(
        serde_json::from_slice::<Value>(&offline.stdout).unwrap()["candidates"],
        json!([])
    );
    let mut proposal = json!({"schema_version":1,"title":"Tablet backend","decision":"Implement the tablet backend in C++.",
        "rationale":"Python was slow on the tablet.","evidence":[entries[0]["id"],entries[1]["id"]]});
    fs::create_dir(root.join(".decided")).unwrap();
    fs::write(root.join(".decided/config.yaml"), "repository_key: DEMO\n").unwrap();
    let import = |proposal: &Value, input: &str| {
        fs::write(root.join("input.json"), proposal.to_string()).unwrap();
        capture(&root, &["--import", "input.json"], input)
    };
    let out = import(&proposal, &data);
    assert!(out.status.success(), "{out:?}");
    let md = String::from_utf8(out.stdout).unwrap();
    assert!(md.contains("# Tablet backend") && md.contains("## Status\n\nProposed"));
    assert!(md.contains("## Context\n\nPython was slow on the tablet."));
    assert!(!md.contains("shipped") && !root.join("decisions").exists());
    for bad in [data.replace("Python", "Java"), r#"{"hits":[]}"#.to_owned()] {
        let rejected = import(&proposal, &bad);
        assert_eq!(rejected.status.code(), Some(1));
        assert!(rejected.stdout.is_empty());
    }
    proposal["decision"] = json!("Change backend\n## Status\nAccepted");
    assert!(!import(&proposal, &data).status.success());
    assert_eq!(
        capture(&root, &["--import", "-"], "").status.code(),
        Some(2)
    );
    fs::remove_dir_all(root).unwrap();
}
