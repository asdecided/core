mod common;
use serde_json::{json, Value};
use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

fn server(cwd: &Path) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_decided-mcp"));
    cmd.current_dir(cwd).arg("--discover");
    cmd
}

fn summary(cwd: &Path) -> Value {
    let mut proc = server(cwd)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let request = json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"get_summary","arguments":{}}});
    writeln!(proc.stdin.take().unwrap(), "{request}").unwrap();
    let out = proc.wait_with_output().unwrap();
    assert!(out.status.success());
    let frame: Value = serde_json::from_slice(&out.stdout).unwrap();
    serde_json::from_str(frame["result"]["content"][0]["text"].as_str().unwrap()).unwrap()
}

#[test]
fn checkout_and_worktree_serve_only_their_own_decisions() {
    let tmp = tempfile::tempdir().unwrap();
    let outer = tmp.path();
    let inner = outer.join("linked worktree");
    let src = inner.join("src/bin");
    fs::create_dir_all(&src).unwrap();
    fs::create_dir(outer.join(".git")).unwrap();
    fs::write(inner.join(".git"), "gitdir: ../.git/worktrees/linked\n").unwrap();
    let fixture = common::scratch("discovery");
    let doc = fs::read_to_string(fixture.join("decision.md")).unwrap();
    fs::remove_dir_all(fixture).unwrap();
    fs::create_dir(outer.join("decisions")).unwrap();
    fs::write(outer.join("decisions/decision.md"), &doc).unwrap();
    fs::write(outer.join("unrelated.md"), &doc).unwrap();
    assert_eq!(summary(outer)["artifacts"]["total"], 1);
    fs::create_dir(outer.join(".decided")).unwrap();
    fs::write(outer.join(".decided/config.yaml"), "audit: [").unwrap();
    fs::write(outer.join(".decided/corpus.md"), "invalid parent manifest").unwrap();
    fs::write(src.join("stray.md"), &doc).unwrap();
    assert_eq!(summary(&src)["empty"], true);
    assert!(!inner.join("decisions").exists());
    fs::create_dir(inner.join("decisions")).unwrap();
    fs::write(inner.join("decisions/decision.md"), doc).unwrap();
    let result = summary(&src);
    assert_eq!(result["artifacts"]["total"], 1);
    assert_eq!(
        Path::new(result["directory"].as_str().unwrap()),
        inner.join("decisions").canonicalize().unwrap()
    );
}

#[test]
fn outside_git_is_empty_and_ambiguous_options_are_rejected() {
    let tmp = tempfile::tempdir().unwrap();
    fs::create_dir(tmp.path().join("decisions")).unwrap();
    fs::write(tmp.path().join("decisions/stray.md"), "unrelated").unwrap();
    assert_eq!(summary(tmp.path())["empty"], true);
    for args in [["--root", "."], ["--transport", "http"]] {
        let output = server(tmp.path()).args(args).output().unwrap();
        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).contains("--discover"));
    }
}

#[cfg(unix)]
#[test]
fn refuses_linked_corpora_and_linked_artifacts() {
    use std::os::unix::fs::symlink;
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    fs::create_dir(root.join(".git")).unwrap();
    let corpus = root.join("decisions");
    symlink(root, &corpus).unwrap();
    assert!(!server(root).output().unwrap().status.success());
    fs::remove_file(&corpus).unwrap();
    fs::create_dir(&corpus).unwrap();
    symlink(root.join("elsewhere.md"), corpus.join("link.md")).unwrap();
    assert!(!server(root).output().unwrap().status.success());
}

#[test]
fn identical_corpora_keep_their_own_cached_paths() {
    let tmp = tempfile::tempdir().unwrap();
    for name in ["one", "two", "one"] {
        let checkout = tmp.path().join(name);
        fs::create_dir_all(checkout.join(".git")).unwrap();
        let corpus = checkout.join("decisions");
        fs::create_dir_all(&corpus).unwrap();
        fs::write(corpus.join("same.md"), "# Same content").unwrap();
        assert_eq!(
            Path::new(summary(&checkout)["directory"].as_str().unwrap()),
            corpus.canonicalize().unwrap()
        );
    }
}
