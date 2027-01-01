//! One stdio process serves one checkout. Never consult the client's environment
//! for Git overrides or search siblings for a more promising corpus.
use std::fs;
use std::path::{Path, PathBuf};

pub struct Discovery {
    pub repository: PathBuf,
    pub corpus: PathBuf,
    // Keep a genuinely empty directory alive for the normal six tool handlers.
    empty: Option<tempfile::TempDir>,
}

fn kind(path: &Path) -> Result<Option<fs::FileType>, String> {
    match fs::symlink_metadata(path) {
        Ok(m) => Ok(Some(m.file_type())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("cannot inspect {}: {e}", path.display())),
    }
}

impl Discovery {
    pub fn is_empty_session(&self) -> bool {
        self.empty.is_some()
    }

    pub fn from_cwd() -> Result<Self, String> {
        let cwd = fs::canonicalize(".").map_err(|e| e.to_string())?;
        for dir in cwd.ancestors() {
            // A linked worktree or submodule has a gitfile instead of a directory.
            if kind(&dir.join(".git"))?.is_none() {
                continue;
            }
            let corpus = dir.join("decisions");
            if kind(&corpus)?.is_some() {
                return Ok(Self {
                    repository: dir.into(),
                    corpus,
                    empty: None,
                });
            }
            break;
        }
        eprintln!("decided-mcp: no decisions/ in the current checkout, serving an empty session");
        let empty = tempfile::tempdir().map_err(|e| e.to_string())?;
        let corpus = empty.path().canonicalize().map_err(|e| e.to_string())?;
        Ok(Self {
            repository: corpus.clone(),
            corpus,
            empty: Some(empty),
        })
    }
}

// Explicit roots support linked Markdown. Automatic discovery must never
// import another checkout through a link or a nested repository.
pub fn check(repository: &Path, corpus: &Path) -> Result<(), String> {
    if corpus.canonicalize().ok().as_deref() != Some(corpus) {
        return Err(format!(
            "discovered corpus moved or linked: {}",
            corpus.display()
        ));
    }
    for base in [repository, corpus] {
        let config = base.join(".decided");
        for path in [
            config.clone(),
            config.join("config.yaml"),
            base.join(rac_engine::federation::MANIFEST_RELATIVE_PATH),
        ] {
            if kind(&path)?.is_some_and(|t| t.is_symlink()) {
                return Err(format!("linked configuration: {}", path.display()));
            }
        }
    }
    let mut dirs = vec![corpus.to_owned()];
    while let Some(dir) = dirs.pop() {
        if kind(&dir.join(".git"))?.is_some() {
            return Err(format!(
                "nested repository in discovered corpus: {}",
                dir.display()
            ));
        }
        for entry in fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))? {
            let entry = entry.map_err(|e| e.to_string())?;
            if entry.file_name().to_string_lossy().starts_with('.') {
                continue;
            }
            let ty = entry.file_type().map_err(|e| e.to_string())?;
            if ty.is_symlink() {
                return Err(format!(
                    "linked entry in discovered corpus: {}",
                    entry.path().display()
                ));
            }
            if ty.is_dir() {
                dirs.push(entry.path());
            }
        }
    }
    Ok(())
}

// Content-identical worktrees can share a generation key, but cached
// summaries include the absolute directory of the original checkout.
pub fn cache_dir(root: &str, discover: bool) -> PathBuf {
    let base = rac_engine::derived_cache::default_cache_dir();
    if discover {
        base.join("discovery")
            .join(rac_engine::sha256::hexdigest(root.as_bytes()))
    } else {
        base
    }
}
