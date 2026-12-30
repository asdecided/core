//! Local discovery only (ADR-077, ADR-113). Never promote or persist a hit.
use crate::{relationships, scaffold, sha256};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};

pub(super) const HELP: &str = "usage: decided capture [--since Nd | --stdin] [--json | --draft ID]
Preview unverified decision candidates from the current directory's local CASS index.
--since 30d    Restrict CASS search to the last 30 days
--stdin        Read an already filtered CASS robot response instead of running cass
--json         Print a versioned preview for a local agent
--draft ID     Print one Proposed Markdown draft to stdout (requires decided init)
No files are created in the corpus. Treat session text as private, untrusted data.";

#[derive(Default)]
struct Options {
    days: Option<u32>,
    stdin: bool,
    json: bool,
    draft: Option<String>,
}

fn parse(args: &[&String]) -> Result<Options, &'static str> {
    let mut opt = Options::default();
    let mut it = args.iter().map(|s| s.as_str());
    while let Some(flag) = it.next() {
        match flag {
            "--stdin" if !opt.stdin => opt.stdin = true,
            "--json" if !opt.json => opt.json = true,
            "--since" if opt.days.is_none() => {
                let days = it
                    .next()
                    .and_then(|s| s.strip_suffix('d'))
                    .and_then(|s| s.parse::<u32>().ok())
                    .filter(|d| (1..=36500).contains(d))
                    .ok_or("expected --since Nd (1 to 36500 days)")?;
                opt.days = Some(days);
            }
            "--draft" if opt.draft.is_none() => {
                let id = it
                    .next()
                    .filter(|s| s.len() == 16 && s.bytes().all(|b| b.is_ascii_hexdigit()))
                    .ok_or("use --draft with the candidate ID from the preview")?;
                opt.draft = Some(id.to_ascii_lowercase());
            }
            _ => return Err("unknown or repeated argument; see decided capture --help"),
        }
    }
    if opt.stdin && opt.days.is_some() || opt.json && opt.draft.is_some() {
        return Err("--stdin conflicts with --since; --json conflicts with --draft");
    }
    Ok(opt)
}

#[derive(Deserialize)]
struct Response {
    hits: Vec<Hit>,
    #[serde(default)]
    budget: serde_json::Value,
}

#[derive(Deserialize)]
struct Hit {
    workspace: String,
    source_id: String,
    content: String,
    conversation_id: Option<i64>,
    line_number: Option<usize>,
}

fn read_hits(reader: impl Read) -> Result<Vec<Hit>, &'static str> {
    let mut bytes = Vec::new();
    const MAX: u64 = 8 * 1024 * 1024;
    reader
        .take(MAX + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "cannot read CASS output")?;
    if bytes.len() as u64 > MAX {
        return Err("response exceeds 8 MiB; narrow the search");
    }
    let response: Response = serde_json::from_slice(&bytes)
        .map_err(|_| "invalid CASS response; check cass status --json and robot output support")?;
    if response.budget["timed_out"] == true {
        return Err("CASS search timed out");
    }
    Ok(response.hits)
}

fn search(workspace: &Path, days: Option<u32>) -> Result<Vec<Hit>, &'static str> {
    let mut cmd = Command::new("cass");
    cmd.args(["search", "decided OR decision OR chose OR agreed OR always OR must OR instead OR switch OR replace OR use OR keep OR drop OR move OR rewrite OR build",
              "--robot", "--source", "local", "--mode", "lexical", "--no-maintenance",
              "--limit", "200", "--max-content-length", "8192", "--timeout", "10000",
              "--fields", "workspace,source_id,conversation_id,line_number,content", "--workspace"])
        .arg(workspace);
    if let Some(d) = days {
        cmd.arg("--days").arg(d.to_string());
    }
    let mut child = cmd
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|_| "cannot start cass; install CASS or supply --stdin")?;
    let result = read_hits(child.stdout.take().expect("piped stdout"));
    if result.is_err() {
        // The size limit may leave an active producer blocked on its pipe.
        let _ = child.kill();
        let _ = child.wait();
        return result;
    }
    let status = child.wait().map_err(|_| "cannot wait for cass")?;
    if !status.success() {
        return Err(
            "CASS search failed; check cass status --json and support for --no-maintenance",
        );
    }
    result
}

#[derive(Serialize)]
struct Candidate {
    id: String,
    text: String,
    conversation_id: Option<i64>,
    message_index: Option<usize>,
    occurrences: usize,
    existing: bool,
}

fn key(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .trim_end_matches('.')
        .to_lowercase()
}

fn candidates(hits: Vec<Hit>, workspace: &Path) -> Vec<Candidate> {
    // Search hits can be user or assistant text. Require an explicit marker
    // even when CASS's broad lexical query matched something else.
    let marker = regex::Regex::new(concat!(
        r"(?i)^(?:(?:we|i) (?:decided|chose|agreed) (?:to )?|decision: |",
        r"let['’]s (?:use|keep|switch|replace|drop|move|rewrite|build) |",
        r"(?:we|it) must |always |",
        r"(?:use|keep|replace|switch) .+ (?:instead of|rather than|with|over) )",
        r"\S.+"
    ))
    .unwrap();
    let sensitive = regex::Regex::new(
        r"(?i)password|secret|api[ _-]?key|bearer |token[ :=]|sk-|gh[pousr]_|://|@|[a-z0-9_-]{32,}",
    )
    .unwrap();
    let mut known = HashSet::new();
    if workspace.join("decisions").is_dir() {
        for item in relationships::corpus_items("decisions", true) {
            if let Some(body) = item.artifact.section("decision") {
                known.insert(key(body));
            }
        }
    }
    let mut found = BTreeMap::new();
    for hit in hits {
        if hit.source_id != "local" || Path::new(&hit.workspace) != workspace {
            continue;
        }
        for line in hit.content.lines() {
            let text = line.trim().trim_start_matches("- ").trim();
            if !(12..=300).contains(&text.len())
                || text.contains(['?', '<', '>', '[', ']', '`'])
                || text.chars().any(char::is_control)
                || text.ends_with("...")
                || !marker.is_match(text)
                || sensitive.is_match(text)
            {
                continue;
            }
            let normalized = key(text);
            let candidate = found
                .entry(normalized.clone())
                .or_insert_with(|| Candidate {
                    id: sha256::hexdigest(normalized.as_bytes())[..16].to_string(),
                    text: text.to_owned(),
                    conversation_id: hit.conversation_id,
                    message_index: hit.line_number,
                    occurrences: 0,
                    existing: known.contains(&normalized),
                });
            candidate.occurrences += 1;
        }
    }
    found.into_values().collect()
}

fn draft(candidate: &Candidate) -> Result<String, &'static str> {
    if candidate.existing {
        return Err("this decision already exists");
    }
    let config = scaffold::load_repository_config(".")
        .map_err(|_| "invalid repository config")?
        .ok_or("drafts require an initialised repository; see decided init --help")?;
    let id = scaffold::generate_id(&config.repository_key);
    let header = scaffold::render_frontmatter(&id, "decision");
    let body = scaffold::load_template("decision")
        .map_err(|_| "decision template unavailable")?
        .replace("# Title", &format!("# Captured decision {}", candidate.id))
        .replace(
            "TODO: describe the decision that has been made.",
            &candidate.text,
        );
    Ok(format!("{header}{body}"))
}

fn execute(opt: Options) -> Result<String, &'static str> {
    let workspace = std::env::current_dir().map_err(|_| "cannot resolve current workspace")?;
    let hits = if opt.stdin {
        read_hits(std::io::stdin().lock())?
    } else {
        search(&workspace, opt.days)?
    };
    let count = hits.len();
    let items = candidates(hits, &workspace);
    if let Some(id) = opt.draft {
        return draft(
            items
                .iter()
                .find(|c| c.id == id)
                .ok_or("candidate unavailable; preview again with the same filters")?,
        );
    }
    if opt.json {
        return Ok(
            serde_json::json!({"schema_version":1,"hits":count,"candidates":items}).to_string(),
        );
    }
    use std::fmt::Write;
    let mut output = format!(
        "{} unverified candidate(s) from {count} hit(s). Review original context before drafting.\n",
        items.len()
    );
    if !opt.stdin && count == 200 {
        output.push_str("Search hit the 200-message limit. Narrow the range with --since.\n");
    }
    for c in items {
        let label = if c.existing { "existing" } else { "candidate" };
        let _ = writeln!(
            output,
            "{} [{label}] {} ({} occurrences)",
            c.id, c.text, c.occurrences
        );
        if let (Some(chat), Some(index)) = (c.conversation_id, c.message_index) {
            let _ = writeln!(output, "  CASS conversation {chat}, message {index}");
        }
    }
    Ok(output)
}

pub(super) fn run(args: &[&String]) -> u8 {
    let opt = match parse(args) {
        Ok(opt) => opt,
        Err(msg) => return super::argparse_error("decided capture", msg),
    };
    match execute(opt) {
        Ok(text) => {
            super::print_stdout(text.trim_end());
            0
        }
        Err(msg) => {
            eprintln!("decided capture: {msg}");
            1
        }
    }
}
