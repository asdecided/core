# CLI Reference

AsDecided ships the native `decided` CLI and the separate `decided-mcp` server.
This page documents the supported CLI commands, their inputs, outputs, and exit
codes.

```bash
decided <command> [arguments] [options]
decided --version
decided <command> --help
```

## Conventions

These apply across every command.

- **`--json`** — most commands accept `--json` to emit machine-readable output
  instead of the human-readable report. JSON output is a stable contract intended
  for tools, IDEs, CI, and agents.
- **Standard input** — `validate`, `inspect`, and `improve` accept `-` in place of a
  file to read Markdown from stdin (e.g. `cat file.md | decided validate -`).
- **Recursion** — directory commands (`validate`, `stats`, `inspect`,
  `relationships`, `review`, `portfolio`, and `index`) recurse into
  subdirectories by default. Pass `--top-level`
  to scan only the immediate directory. `--recursive` is accepted explicitly for
  clarity but is already the default.
- **Exit codes** — every command follows the same convention:

  | Code | Meaning |
  | --- | --- |
  | `0` | Success |
  | `1` | Validation or relationship check failed |
  | `2` | Usage or I/O error (bad arguments, file not found, not a directory) |

---

## corpus digest

Calculate the canonical pin for a parent corpus that is already materialised
on disk. The command is read-only: it does not clone, fetch, update, write, or
repin the parent.

```bash
decided corpus digest --root vendor/standards --corpus decisions
decided corpus digest --version 2 --root vendor/standards --corpus decisions
```

`--root` is the parent repository root and bounds configuration discovery to
exactly `<root>/.decided/config.yaml`; the command never inherits a config from
an ancestor. `--corpus` is a relative directory below that root. The config
must declare an explicit valid `corpus.source`. On success stdout is exactly a
full lowercase pin followed by a newline:

```text
sha256:899d5cdfa52b90a157b018dceb20f4f2901e0d56c91b089c12286c0b8b7b3325
```

Digest version 1 hashes the fixed domain bytes
`asdecided-corpus-digest-v1\0`, then length-framed records. Each record is a
one-byte tag, an unsigned 64-bit big-endian byte length, and the raw payload:

1. tag `0x01`: parent `corpus.source` UTF-8 bytes;
2. tag `0x02`: exact governing `.decided/config.yaml` bytes; then
3. for every discovered Markdown file in corpus-relative POSIX UTF-8 path
   order, tag `0x03` for the path bytes and tag `0x04` for its exact content
   bytes.

Checkout location, timestamps, filesystem iteration order, hidden paths, and
non-`.md` files do not enter the digest. Absolute or `..` corpus paths, path
escape, and traversed symlinks are rejected with stable `parent-corpus-*`
errors. Exit `0` means the digest was calculated; exit `1` means the bounded
materialisation could not be safely snapshotted.

Manifest version 2 uses the explicit `--version 2` command. Its
`sha256-v2:<64 lowercase hex>` digest also commits to whether
`.decided/corpus.md` is present and, when present, its exact bytes. Those bytes
bind the parent's own outgoing edges and pins, so graph updates are repinned
bottom-up. The owned Markdown snapshot excludes every direct materialisation
subtree declared by that manifest. The default command, version-1 digest,
`sha256:` prefix, and single-parent workflow remain unchanged.

---

## corpus status

Verify and inspect a manifest-version-2 federation closure from its current
local bytes:

```bash
decided corpus status [DIRECTORY]
decided corpus status [DIRECTORY] --json
```

`DIRECTORY` defaults to `decisions/` when that conventional directory exists,
otherwise to the current directory. The command uses the same immutable graph
loader as validation, retrieval, enforcement, export, cache, and MCP. It does not
fetch, refresh, repin, or write anything. Output is produced only after every
physical route, configured source, canonical pin, inherited artifact, and
override has passed verification.

The human report shows logical sources, canonical source routes, physical-route
counts, exact pins, edges, materialisation paths, artifact projections,
overrides, graph depth, and read-only boundaries. The stable JSON response has
`schema_version: "1"`, `status: "verified"`, and these top-level objects:

- `verification` — no network access, exact pins verified, immutable snapshots;
- `summary` — source/edge/route/depth and catalog/effective/local counts;
- `sources[]` — identity, layer, pin, route, paths, counts, and writability;
- `edges[]` — owner-local alias, target, declared/canonical pin, and physical path;
- `read_only_roots[]` — every protected physical materialisation.

Exit `0` means the complete closure verified. Exit `1` means the manifest is
not version 2 or verification failed; a closure failure emits no partial JSON.
Exit `2` means the requested directory is unavailable.

---

## corpus explain

Explain a source-contextual artifact resolution without changing the corpus:

```bash
decided corpus explain <REFERENCE> [DIRECTORY]
decided corpus explain <REFERENCE> [DIRECTORY] --json
decided corpus explain <REFERENCE> [DIRECTORY] --from <CORPUS_SOURCE>
```

`DIRECTORY` uses the same `decisions/`-then-current-directory default and the
context defaults to the root source.
`--from` evaluates the same reference from another immutable source in the
verified closure, which is useful when aliases or visible parents differ by
authoring context.

The report distinguishes historical candidates, the selected source-owned
record, and the root-effective terminal. It lists context-visible sources and
direct aliases, then shows every applicable override's owner, target,
replacement, Decision rationale, and `overridden` / `replacement` / `lineage`
state. Qualified references select history while still showing its effective
terminal; unqualified references select the one converged terminal.

The JSON response has `schema_version: "1"` and a stable `outcome`:
`resolved`, `ambiguous`, `not-found`, `unknown-context`, `invalid-reference`, or
`canonical-id-required`. A resolved result exits `0`. Every diagnostic outcome
still emits the complete human or JSON explanation and exits `1`. Loader and
pin failures fail closed before an explanation is rendered.

See [Corpus Federation](federation.md) and the
[runnable diamond example](https://github.com/asdecided/core/tree/main/examples/federation).

---

## validate

Validate an artifact — or every artifact in a directory — for structural and
content issues.

- **Input:** `decided validate <path>` — a Markdown file, a directory, or `-` for stdin.
- **Options:** `--json` · `--top-level` · `--recursive` (directory mode) ·
  `--no-cache` / `--verify` (directory-validation cache controls) ·
  `--corpus DIR` (stdin / single-file mode — see below)
- **Exit codes:** `0` no errors · `1` validation errors · `2` path not found / unreadable

**Directory validation is incremental by default (ADR-106, default-on per
ADR-112).** A per-file result cache keyed on each file's content hash × the
active config fingerprint means re-validating a large corpus after a small
change does work proportional to what changed rather than to corpus size. It is
disposable and byte-identical to the uncached run: a changed config invalidates
the affected results, and a corrupt or missing cache recomputes from scratch.
`--no-cache` revalidates every file from disk for one invocation (setting
`DECIDED_NO_CACHE=1` does the same environment-wide), and `--verify` forces the
freshness check to re-read every file's bytes — the full-hash floor that
catches the one rewrite shape the default stat scan accepts (a size- and
mtime-preserving in-place rewrite, ADR-105's S5).

```bash
decided validate login-flow.md
```

```text
PASS  login-flow.md
  warning [missing-risks] login-flow.md
          No ## Risks section (optional, but recommended).

0 error(s), 1 warning(s).
```

Warnings do not fail the run; only errors return exit `1`. Use `--json` for the
structured form (`valid`, `errors[]`, `warnings[]` with stable `code` fields).

Given a directory, `validate` classifies every `*.md` file and validates each
against its own artifact schema:

```bash
decided validate decisions/
```

```text
PASS  decisions/ — 66 artifact(s) checked: 66 valid, 24 skipped (unknown type).
```

Files that match no known schema are **skipped**, not failed — being a plain
document is a valid outcome (see [ADR-010](artifacts.md#documents-vs-artifacts)).
Only validation *errors* in recognized artifacts fail the run. The `--json` form
reports `summary` counts plus a per-file `files[]` list with `status`
(`valid` / `invalid` / `skipped`) and issues.

### Corpus-aware single-document validation (`--corpus`)

Plain `decided validate -` is single-document: it cannot resolve cross-artifact
references, so it cannot tell that a *proposed* edit introduces a reference to a
decision the team has retired. Pass `--corpus DIR` (with stdin `-` or a single
file) to validate the proposed document **and** resolve its outbound references
against the live corpus at `DIR`:

```bash
cat proposed-roadmap.md | decided validate - --corpus decisions/
```

```text
FAIL  -

Corpus references
  Related Decisions:
  ✗ adr-014-legacy-auth superseded

0 error(s), 0 warning(s), 1 corpus reference finding(s).
```

- **Input:** the proposed document on stdin (`-`) or a single file; `--corpus`
  points at the corpus directory.
- **What it checks:** the document's own structural validation (exactly as
  without `--corpus`), **plus** the document's references resolved against the
  corpus — references to **retired** (superseded/deprecated) or **missing**
  decisions, and other reference findings (wrong target type, etc.). Only the
  proposed document's *own* outbound references are reported; pre-existing corpus
  findings are not.
- **Exit codes:** `0` clean · `1` any structural error **or** any corpus
  reference finding · `2` usage (`--corpus` with a directory target, or a
  `--corpus` path that is not a directory).
- **Editing an existing artifact:** when the proposed document carries the same
  canonical identity as an on-disk artifact (its frontmatter `id` or `## ID`),
  that on-disk counterpart is excluded from the corpus index, so the edit is
  validated as a *replacement* — no spurious duplicate-identity or
  self-reference finding. A stdin document identified only by path (`-`) does not
  collide and is validated against the whole corpus as-is.

This is the engine seam the generated Claude Code pre-edit hook pipes proposed
content into; see [Agent integration](governance.md#agent-integration-context-supply-and-enforcement).
Validation stays in `decided` — the hook computes nothing
([ADR-067](https://github.com/asdecided/core/blob/main/decisions/decisions/adr-067-agent-integration-boundary.md),
[ADR-063](https://github.com/asdecided/core/blob/main/decisions/decisions/adr-063-non-python-clients-are-thin.md)).

---

## diff

Compare two versions of a requirement file and report what changed.

- **Input:** `decided diff <old> <new>` — two Markdown files.
- **Options:** `--json`
- **Exit codes:** `0` success · `2` file not found / unreadable

```bash
decided diff examples/example_dashboard_v1.md examples/example_dashboard_v2.md
```

```text
Added Requirements

+ REQ-004 User can schedule a weekly usage summary email

Removed Requirements

- REQ-003 User can export the current chart as a CSV file

Modified Requirements

~ REQ-002
  Before: User can filter usage charts by date range
  After:  User can filter usage charts by date range and by team
```

---

## stats

Summarize a directory of artifacts: counts, quality signals, and per-type breakdowns.

- **Input:** `decided stats <directory>` — scanned recursively for `*.md`.
- **Options:** `--json`
- **Exit codes:** `0` analyzable content found, or an empty corpus (day-one is
  not a failure) · `1` files exist but none are valid known artifacts · `2` not
  a directory

On an empty corpus, `stats` (like `validate`, `review`, and `portfolio`) exits 0
and prints a next-step line pointing at `decided quickstart`. The summary JSON
carries an additive `empty` boolean.

```bash
decided stats decisions/
```

Reports feature/requirement/decision/roadmap/design/risk counts, missing recommended
sections, and a list of files that matched no schema (not errors — see
[ADR-010](artifacts.md#documents-vs-artifacts)).

---

## Ingestion boundary

The native engine does not expose an `ingest` subcommand. Initial corpus
creation from DOCX, PDF, HTML, PPTX, XLSX, or note-tool exports belongs in the
ancillary Python connectors repository:
[`asdecided/connectors`](https://github.com/asdecided/connectors).

Those connectors produce reviewable Markdown drafts. Once the drafts are in
your repository, use the native CLI to inspect and validate them:

```bash
decided inspect draft.md
decided validate draft.md
```

Ingestion is deliberately outside the engine's normal runtime and CI surface;
the native CLI remains the deterministic validator, index, and MCP server.

---

## inspect

Identify a document's artifact type and which sections are present or missing. Works
on a single file or a whole directory.

- **Input:** `decided inspect <file|directory>` — or `-` for stdin (single file only).
- **Options:** `--json` · `--verbose` (classification breakdown and score, single
  file only) · `--top-level` · `--recursive`
- **Exit codes:** `0` (a completed inspection always succeeds — `Unknown` is a valid result)

```bash
decided inspect login-flow.md
decided inspect . --json            # aggregate type counts for a directory
```

```text
Artifact Type: Requirement
Confidence: 71%

Present Sections:
  ✓ Problem
  ✓ Requirements
  ✓ Success Metrics

Missing Sections:
  ✗ Risks
  ✗ Assumptions
```

---

## improve

Suggest the sections an artifact is missing, optionally as ready-to-paste templates.

- **Input:** `decided improve <file>` — or `-` for stdin.
- **Options:** `--json` *or* `--template` (mutually exclusive)
- **Exit codes:** `0` (suggestions are advice, not failure)

```bash
decided improve login-flow.md             # list missing sections
decided improve login-flow.md --template  # emit Markdown stubs to paste in
```

---

## schema

Show registered artifact schemas and starter templates.

- **Input:** `decided schema [name]` — `requirement`, `decision`, `roadmap`, `prompt`, `design`, or `risk`, or a type a pinned spec bundle declares.
- **Options:** `--list` (list all schema names) · `--json` *or* `--template`
  (mutually exclusive) · `--corpus <dir>` (list the effective registry of that
  corpus, inherited types included) · `--list` cannot be combined with a schema name
- **Exit codes:** `0` success · `1` the corpus's federation or spec bundle cannot be composed · `2` unknown schema name, `--corpus` not a directory, or flag misuse

```bash
decided schema --list                  # the six artifact types (plus the local corpus's pinned bundle types)
decided schema --list --corpus decisions   # the same plus every type inherited from a federation parent
decided schema requirement             # required / recommended / optional sections
decided schema decision --template     # starter Markdown for a decision
decided schema roadmap --json          # machine-readable schema
decided schema runbook --corpus decisions  # a type declared by a parent's bundle
```

A repository that pins a spec bundle in `.decided/config.yaml` (see
[Custom artifact types](validation.md#custom-artifact-types-spec-bundles))
lists its declared types after the built-ins; `schema <type> --template` and
`decided new <type>` render them from the bundle's starter bodies. In a
federated repository the types inherited from parents (ADR-150) are part of
the effective registry: `decided new` composes the closure first and its
identifier-collision scan covers the composed closure of the top-level corpus
directory holding the target plus every other file in the repository, so an
identifier issued in a sibling directory or by a replaced parent artifact is
not reused; `schema` and `templates` list them when given
`--corpus <dir>`, which composes that directory's closure, and list the
local registry only when run without it. `--corpus` names a corpus directory;
the root of a version-1 child is its corpus, while the root of a version-2
federation is not and is refused with the same `federated-corpus-snapshot-failed`
error `decided validate <root>` reports.

---

## relationships

Inspect — and optionally validate — explicit references between artifacts in a file
or directory.

- **Input:** `decided relationships <path>` — a directory or a single Markdown file.
- **Options:** `--validate` (resolve every reference; exit `1` on any broken,
  ambiguous, self-referencing, or duplicate-identifier finding) · `--json` ·
  `--top-level` · `--recursive`
- **Exit codes:** `0` relationships found / all references valid · `1` validation
  issues · `2` path not found

```bash
decided relationships decisions/              # list the references RAC discovered
decided relationships decisions/ --validate   # check that every reference resolves
```

Finding no relationships is **not** an error. See [relationships.md](relationships.md)
for the issue codes `--validate` reports.

---

## rename

Safely rename an artifact id across the whole corpus. Renaming an id by hand
corrupts links — every inbound reference to the old id silently dangles. `rac
rename` computes the corpus-wide edit set deterministically and reversibly, so the
references and the artifact's own identity move together. The engine owns the edit
set; editors and other clients preview and invoke it, never computing references
themselves (ADR-063).

- **Input:** `decided rename <old-id> <new-id> <directory>` — the existing id (or one
  of its aliases), the new human id (e.g. `ADR-099`), and the corpus to scan.
- **Options:** `--apply` (write the edits; default is a dry-run preview) · `--json`
  (the stable plan/result contract, ADR-007) · `--top-level`
- **Exit codes:** `0` a valid plan was previewed (dry run) or applied · `1` the
  rename was **refused** (`old-id` not found or ambiguous, `new-id` invalid or
  colliding, or `old-id` is only a filename-derived alias) — nothing is written ·
  `2` not a directory

```bash
decided rename ADR-001 ADR-099 decisions/            # dry run — preview the edit set
decided rename ADR-001 ADR-099 decisions/ --apply    # apply it; references + identity move together
decided rename ADR-001 ADR-099 decisions/ --json     # the plan as a stable dict
```

**What it rewrites.** Two things, deterministically:

1. **Inbound references** — every `## Related X` / `## Supersedes` list line whose
   reference token equals `old-id`. Only the token is replaced; surrounding text is
   preserved verbatim, so `- ADR-001 (blocked)` becomes `- ADR-099 (blocked)` (the
   raw reference text is the source of truth, ADR-016). A line that names a
   *different* alias of the same target is left untouched — the rename operates on
   the `old-id` token specifically.
2. **The target's own identity** — the one declared, editable identity field that
   equals `old-id`: the canonical frontmatter `id`, a `## ID` section value, or the
   type's declared id section. The file is **not** renamed and the canonical
   frontmatter `id` is changed only when `old-id` *is* that value.

**When it refuses.** If `old-id` resolves only through a filename-derived alias
(the filename prefix or stem) there is no in-file token to rewrite without renaming
the file, which is out of scope — so the rename refuses rather than leave `new-id`
dangling. It also refuses an `old-id` that is unknown or ambiguous, and a `new-id`
that is malformed or already names another artifact (which would create a duplicate
identity). The native engine additionally confines mutation to the canonical
corpus root (ADR-129): a Markdown symlink, an unresolvable edit path, or a path
that resolves outside the requested root is refused as `symlink-path` or
`path-outside-root`. The human dry run identifies the offending path; the
JSON plan carries it in `target_path`. Every refusal leaves the corpus
untouched and exits `1`.

**Guarantees.**

- **Deterministic** — the same inputs produce a byte-identical plan; edits are
  ordered by path then line (ADR-002).
- **Reversible** — applying `rename <new> <old>` after a rename restores the
  original bytes. No semantic inference happens anywhere.
- **Transactional** — every affected file is preflighted and staged before
  replacement. Same-directory backups allow reverse-order rollback when a
  later replacement fails; the command reports `corpus restored` or an
  explicit incomplete-recovery error rather than silently leaving a partial
  rename (ADR-130).
- **Clean afterwards** — after `--apply`, `decided relationships <dir> --validate` is
  clean: every inbound reference resolves to the renamed artifact.

The `--json` plan is `{ ok, reason, old_ref, new_ref, target_path,
identity_field, files_changed, reference_edits, identity_edits, edits[] }`, where
each edit is `{ path, line, old_line, new_line, kind }` (`kind` is `"reference"` or
`"identity"`). On refusal, `ok` is `false` and `reason` is one of the stable codes
`old-ref-not-found`, `old-ref-ambiguous`, `new-ref-invalid`, `new-ref-collides`,
`old-ref-filename-only`, `symlink-path`, `path-outside-root`. The `--apply` result is `{ applied, old_ref, new_ref,
target_path, files_changed, reference_edits, identity_edits }`.

In the editor, **RAC: Rename artifact id** runs this dry run, shows the affected
files and lines as a preview, and on confirm applies it — the extension previews
and invokes the engine plan, it never computes references (ADR-063). The
**add relationship** code action inserts a resolvable reference into the right
`## Related X` section, and the missing-section quick-fix bodies are sourced from
`decided schema <type>` so they cannot drift from the canonical schema.

---

## review

Review an entire repository in one command: validate every artifact, check
every relationship, and report what needs attention — worst problems first.

- **Input:** `decided review <directory>` — scanned recursively for `*.md`.
- **Options:** `--json` · `--top-level` · `--recursive` · `--stale-after [DAYS]`
- **Exit codes:** `0` no blocking issues · `1` invalid artifacts or broken
  relationships found · `2` not a directory

```bash
decided review decisions/
decided review decisions/ --stale-after        # nudge if nothing written in 14 days
decided review decisions/ --stale-after 30     # custom window
```

`--stale-after [DAYS]` adds an advisory **write-cadence** finding when no
artifact has been committed within the window (default 14 days when the flag is
given without a value). It is informational and **never** changes the exit code,
so it is safe in CI; it needs git history and is silent outside a git repository
or on an empty corpus. The framing is capture cadence, not work tracking
(ADR-017).

Review also surfaces the advisory **`suspect-artifact` drift** finding — the same
git-native signal `decided doctor` reports, beside the cadence nudge: a referring
artifact whose resolved relationship target was committed more recently than it
was. It is advisory (never changes the exit code) and silent outside git. See the
[`doctor` section](#suspect-artifact) for the full definition.

## doctor

One front door for **corpus health**. `decided doctor` runs validation and
relationship-integrity checks in a single pass and adds the diagnostics no other
command provides, returning one verdict with a paste-ready fix per finding. It is
deterministic and offline (no AI, no network) and never edits content — every
finding is a report or a suggestion you act on (ADR-065).

- **Input:** `decided doctor <directory>` — scanned recursively for `*.md`.
- **Options:** `--json` · `--hub-threshold N` (default 20) · `--top-level` ·
  `--recursive`
- **Exit codes:** `0` no errors (warnings are advisory and do not fail) · `1` a
  structural-validation or relationship-integrity **error** · `2` not a directory

```bash
decided doctor decisions/
decided doctor decisions/ --json
```

Finding codes (the `error`-severity ones set the exit code; `warning`-severity
ones are advisory and exit `0`):

| Code | Severity | Meaning |
| --- | --- | --- |
| `invalid-artifact` | error | structural validation failed (see `decided validate`) |
| `relationship-*` | error / warning | relationship-integrity issues (see `decided relationships --validate`) |
| `orphaned-artifact` | warning | nothing references this artifact |
| `high-fan-out-hub` | warning | more resolved edges than `--hub-threshold` |
| `injection-style-content` | warning | instruction-like content flagged for review |
| `unlinked-reference` | warning | the body names another artifact with no declared edge |
| `suspect-artifact` | warning | a resolved reference target changed after this artifact did |

### unlinked-reference

An artifact's body often names another artifact in prose — an ADR id such as
`adr-074`, or a filename stem — without a matching `## Related` edge. The link is
real and intended; the declared graph just does not carry it. `unlinked-reference`
surfaces each such mention as an advisory suggestion with a paste-ready line, so
the validated graph gets as complete as the prose already implies (ADR-082).

It **suggests, never applies** (ADR-082): the detector writes no edge — promotion
stays a reviewed human edit (ADR-074, ADR-065), so it never changes the
`decided validate` / `decided relationships --validate` contract and always exits `0`.
Matching is deterministic and offline (ADR-002, ADR-066): a mention is a body
token that resolves — through the same resolver validation uses — to another
artifact by **canonical id, `<letters>-<digits>` filename ref, or declared
alias**. The `## Related` sections themselves, fenced code blocks, and
self-references are excluded; title and free-text matching are out of scope. To
promote a suggestion, add its line (for example `- adr-074`) under the named
`## Related <Type>` section.

### suspect-artifact

A target artifact can change while everything referencing it stays untouched, so
the reference silently goes stale. `suspect-artifact` is the git-native equivalent
of the "suspect link" enterprise review tools surface: for every **resolved**
relationship edge, it compares git's last-committed date of the target against the
referrer's, and flags the referrer when the target changed **more recently**. The
finding names the newer target and both commit dates as facts and recommends
review — never a correctness verdict, and never an auto-fix (ADR-034).

It is derived purely from git history and the validated relationship graph
(ADR-045, ADR-074): only declared, resolvable references participate, so external
references (tickets, `verified by`) are excluded (ADR-087). It is advisory (always
exits `0`) and degrades to nothing outside a git repository or where history
cannot answer (shallow clones, untracked files). `decided review` surfaces the same
finding through its advisory channel. To clear one, review the referrer and commit
any update it needs — a newer commit on the referrer resolves the finding.

## coverage

Report typed **traceability coverage gaps** over the corpus relationship graph —
where the knowledge graph is incomplete, distinct from `decided doctor`'s integrity
checks. Three deterministic gap classes: **unscheduled** requirements (no roadmap
references them), **unapplied** decisions (no requirement or roadmap references
them), and **unscoped** roadmaps (referencing no requirement).

- **Input:** `decided coverage <directory>` — scanned recursively for `*.md`.
- **Options:** `--json`
- **Exit code:** always `0` — coverage is **advisory**, a completeness signal for
  human judgement, never a build failure (a roadmap may precede its requirements,
  a decision may be recorded before anything applies it). It stays out of the
  `decided gate` enforcement path (ADR-049).

```bash
decided coverage decisions/
decided coverage decisions/ --json
```

```text
Repository Review
=================

Directory:  decisions/
Artifacts:  90

  Requirement    19
  Decision       27
  Roadmap        11
  Design         9
  Unknown        24

Validation
----------

  Valid:    66
  Invalid:  0
...
```

Findings are grouped by priority, highest impact first:

| Priority | Finding | Blocks (exit `1`) |
| --- | --- | --- |
| 1 | Invalid artifacts (validation errors) | yes |
| 2 | Broken relationships (unresolvable references) | yes |
| 3 | Unrecognized artifacts (no schema matched) | no — advisory |
| 4 | Missing recommended information | no — advisory |

Every finding carries a concrete suggested action (`decided validate <file>`,
`decided relationships <dir> --validate`, `decided improve <file> --template`, …) and
an `impact` sentence explaining why it matters (additive in v0.8.11), and
the report ends with the same health score `portfolio` computes. The `--json`
form is a stable contract (`schema_version: "1"`) with `ok`, `artifacts`,
`validation`, `relationships`, `health`, `issues[]` (each with `priority`,
`severity`, `path`, `identifier`, `code`, `message`, `action`, `impact`),
and `actions[]`.

`review` composes the same analysis `portfolio` runs; use `portfolio` for a
one-screen summary and `review` when you want the prioritized worklist.

---

## gate

Enforce a corpus in one command: run validation, relationships, and review, then
classify every finding as **blocking** or **advisory** under the corpus
enforcement policy. The single enforcement entry point — one exit code, one SARIF
document — used by the PR-gate Action.

- **Input:** `decided gate <directory>` — scanned recursively for `*.md`.
- **Options:** `--json` · `--sarif` (mutually exclusive) · `--top-level` ·
  `--code` · `--repository PATH` · `--base REF` · `--full`
- **Exit codes:** `0` nothing blocking · `1` a blocking finding (or malformed
  `.decided/config.yaml`) · `2` not a directory

```bash
decided gate decisions/                # human summary
decided gate decisions/ --json         # stable JSON contract (schema_version "1")
decided gate decisions/ --sarif        # one SARIF 2.1.0 document over all findings
decided gate decisions/ --code --base origin/main  # include Sentry code checks
```

Which findings block versus merely annotate is governed by an optional
`enforcement:` section in `.decided/config.yaml` (`blocking` / `advisory` / `off`
lists of finding codes). With no policy, the gate's verdict is exactly
`validate ∧ relationships ∧ review`. The `--json` envelope carries `ok`,
`blocking_count`, `advisory_count`, and `findings[]` (each with `source`, `code`,
`severity`, `enforcement`, `path`, `line`, `message`); `--sarif` emits one
combined document for GitHub Code Scanning. See
[Governance](governance.md) for the policy shape and fleet-readiness guidance.

---

## sentry

Enforce the machine-checkable subset of live decisions against source code.
Rules are declared in a decision artifact's versioned `## Code Constraints`
YAML block. Enforcement is deterministic and offline: glob matching, regular
expressions, and language-specific import extraction only—no model judge.

- **Input:** `decided sentry <corpus-directory>`
- **Options:** `--repository PATH` (default `.`) · `--base REF` (required for
  diff enforcement) · `--full` (check the complete tree instead) · `--json` ·
  `--sarif` (mutually exclusive) · `--top-level`
- **Exit codes:** `0` no violations · `1` a malformed constraint or code
  violation · `2` bad arguments, repository, or Git base

```bash
decided sentry decisions/ --base origin/main
decided sentry decisions/ --full --json
```

Every report separates two measurements:

- **Corpus adoption:** constrained live Decisions divided by all live Decisions.
- **Eligible coverage:** constrained Decisions divided by Decisions explicitly
  classified as deterministically eligible.

It also publishes classified, unclassified, eligible, constrained, and active
rule counts. A Decision may declare `eligibility: ineligible` with a required
reason and no rules. Decisions without a classification remain visibly
unclassified; Sentry never infers eligibility from prose.

In diff mode, `forbid_pattern` and `forbid_import` report only matches that
intersect changed lines. `require_pattern` checks each matching file changed by
the diff; if no matching file changed, that rule is outside the diff's scope.
In `--full` mode every matching file is checked, and a `require_pattern` glob
that selects no file is a blocking `code-constraint-empty-match` finding.

---

## watchkeeper

Review product knowledge *changes* between two repository states: what was
added, modified, or removed, and how validation, relationships, and repository
statistics moved. `review` answers "what needs attention now?"; `watchkeeper`
answers "what changed, and how did it move the repository?".

- **Input:** `decided watchkeeper [directory]` — the corpus to compare (default:
  `decisions/` when present, else the current directory). The working tree is the
  head state.
- **Options:** `--base REF` (default `main`) · `--head REF` ·
  `--format human|json|github` · `--json` (alias for `--format json`) ·
  `--fail-on error|warning|none` (default `error`) · `--no-annotate`
- **Exit codes:** `0` nothing requiring attention under the chosen policy
  (always, with `--fail-on none`) · `1` review recommended (`--fail-on
  error`) or any warning finding (`--fail-on warning`) · `2` not a
  directory, unknown revision, or not inside a git repository

`--base` and `--head` each accept a git revision (`main`,
`origin/some-branch`, a commit SHA) **or** an existing directory path —
directories are compared as-is, with no git involved. Revisions are
materialized read-only via `git archive` (ADR-043): nothing mutates your
repository, and only the corpus subpath is extracted.

```bash
decided watchkeeper decisions/ --base main
```

```text
RAC Watchkeeper
===============

Directory:  decisions/
Comparing:  main → decisions/

Changed Artifacts
-----------------

  + requirements/billing.md  (requirement)
  ~ requirements/checkout.md  (requirement)
  - requirements/legacy-upload.md  (requirement)

Validation
----------

  Valid:    5 → 4
  Invalid:  0 → 1

  Newly invalid:
    ✗ requirements/payouts.md

Relationships
-------------

  Total:    3 → 3
  Broken:   0 → 1

  New issues:
    ! decisions/adr-001-payment-provider.md — Related Requirements reference 'legacy-upload' (relationship-target-not-found)

Repository Changes
------------------

  Requirement    3 → 3
  Total          5 → 5
```

Artifacts are matched by corpus-relative path, so a renamed artifact reports
as removed plus added. A base revision that predates the corpus directory
compares against an empty base — a brand-new corpus is a valid
"everything added" review.

The report ends with deterministic **intent findings** (v0.12.1) — changes
that reduce product clarity, flagged for human attention without judging
correctness:

| Code | Fires when | Severity |
| --- | --- | --- |
| `specificity_regression` | a measurable requirement loses its numbers | warning |
| `ambiguity_introduced` | an ambiguous term (easy, intuitive, simple, seamless, user-friendly, scalable, fast, quickly, robust, flexible) newly appears in a requirement | warning |
| `constraint_weakened` | mandatory wording (must, shall) becomes hedged (should, may, could) | warning |
| `constraint_removed` | a requirement with mandatory wording is removed | warning |
| `acceptance_criteria_removed` | a filled Acceptance Criteria section disappears or empties | warning |
| `success_measures_removed` | a filled Success Measures/Metrics section disappears or empties | warning |
| `unlinked_scope` | a new artifact declares no relationships and nothing references it | warning |
| `relationship_impact` | a modified or removed artifact is referenced by others | info |

Every check is token-boundary, casefolded, and explainable: each finding
carries a one-sentence `detail` and the triggering text as diff-style
`evidence`.

```text
Findings (2)
--------

  ! [specificity_regression] requirements/checkout.md
      Measurable requirement REQ-001 became vague.
      - Payment confirmation must complete within 2 seconds
      + Payment confirmation should complete quickly

  · [relationship_impact] requirements/checkout.md
      Modified artifact is referenced by 1 artifact(s).
      adr-001
```

The report ends with a deterministic **review verdict** (v0.12.2). Review
is recommended when artifacts become invalid, relationship references
break, or a clarity-regression finding fires (`specificity_regression`,
`constraint_weakened`, `constraint_removed`, `acceptance_criteria_removed`,
`success_measures_removed`). Ambiguity, unlinked scope, and relationship
impact inform but never recommend on their own. `--fail-on` turns the
verdict into CI policy: `error` (default) fails when review is recommended,
`warning` also fails on any warning finding, `none` never fails but still
prints the full report.

`--format github` renders for GitHub workflows with no GitHub API
dependency: **stdout** is a Markdown report for `$GITHUB_STEP_SUMMARY`
(change table, delta tables, findings, verdict); **stderr** carries
workflow-command annotations (`::error` for recommendation triggers,
`::warning` / `::notice` for the rest) with repository-relative file paths,
which the runner turns into inline annotations. `--no-annotate` suppresses
the stderr stream:

```bash
decided watchkeeper decisions/ --base "origin/$GITHUB_BASE_REF" --format github > "$GITHUB_STEP_SUMMARY"
```

The `--json` form is a stable contract (`schema_version: "1"`) with `base`,
`head`, `directory`, `changes[]` (each with `change`, `type`, `id`, `title`,
`path`, `base_status`, `head_status`, and a requirement-level `diff` for
modified artifacts), `validation` (per-side counts plus `newly_invalid` /
`newly_valid`), `relationships` (per-side summaries plus `new_issues` /
`resolved_issues`), `stats` (per-type and total counts for both sides),
`findings[]` (each with `code`, `severity`, `path`, `identifier`, `detail`,
`evidence`; additive in v0.12.1), and `review` (`recommended` plus
`reasons[]` with `code` and `reason`; additive in v0.12.2).

To run Watchkeeper on pull requests with the bundled GitHub Action and
reusable workflow, see **[watchkeeper.md](watchkeeper.md)**.

---

## portfolio

A one-screen repository intelligence summary: artifact counts by type, validity,
completeness, relationship coverage, an attention list, and a health score.

- **Input:** `decided portfolio <directory>` — scanned recursively for `*.md`.
- **Options:** `--json` · `--top-level` · `--recursive`
- **Exit codes:** `0` success · `2` not a directory

```bash
decided portfolio decisions/
```

---

## index

Produce a flat inventory of every artifact — id, type, title, and path — so other
tools can build navigation without re-scanning files.

- **Input:** `decided index [directory]` — defaults to the current directory; scanned
  recursively for `*.md`.
- **Options:** `--json` · `--top-level` · `--recursive`
- **Exit codes:** `0` success · `2` not a directory

```bash
decided index decisions/
decided index decisions/ --json
```

```json
{
  "schema_version": "1",
  "directory": "decisions/requirements/",
  "recursive": true,
  "artifact_count": 4,
  "artifacts": [
    {
      "id": "rac-documentation-structure",
      "type": "unknown",
      "title": "REQ-Documentation-Structure",
      "path": "decisions/requirements/rac-documentation-structure.md"
    }
  ]
}
```

---

## export

Project the corpus into a derived view. One walk, several mutually-exclusive
modes; the default writes the viewer JSON payload to stdout. Exports are build
artifacts — existing output is overwritten.

- **Input:** `decided export [directory]` — scanned recursively for `*.md` (default: current directory).
- **Modes:** *(default)* viewer JSON to stdout · `--html` (self-contained Portal file) · `--okf` (OKF v0.2 Markdown bundle) · `--documents` (JSONL for memory/RAG backends) · `--graph` (typed node+edge JSON for graph backends) · `--schema <viewer|documents|graph>` (the packaged JSON Schema, without reading a corpus) · `--agent-rules` (per-client agent-context files; see its own behaviour)
- **Options:** `--out <path>` (only `--html`/`--okf`/`--agent-rules`; the stdout modes are pipeable) · `--json` (no-op for the default mode) · `--local-only` (viewer/HTML, documents, and graph projections only) · `--at <revision>` (read-only point-in-time viewer, documents, or graph export) · `--since <revision>` (documents or graph change feed from that revision to the working tree, or to `--at`)
- **Exit codes:** `0` success, including an empty change feed · `1` historical object, materialization, or federation validation failure · `2` not a directory, an unknown revision, a non-Git directory used with `--at` or `--since`, an unsupported option combination, or `--out` given to a stdout mode

```bash
decided export decisions/                      # viewer JSON to stdout
decided export decisions/ --documents          # JSONL, one record per artifact
decided export decisions/ --graph              # typed node+edge graph
decided export decisions/ --documents --at v0.29.0 # historical JSONL
decided export decisions/ --documents --since v0.29.0 --at v0.30.0 # change feed
decided export decisions/ --local-only         # writable child records only
decided export --schema documents              # Draft 2020-12 record schema
decided export decisions/ --html --out asdecided.html
```

When `.decided/corpus.md` declares a verified parent, viewer, documents, and
graph exports include inherited records by default. Records and edges carry
their own source, layer, and verified-pin provenance; explicit overrides retain
both the parent history and local replacement. `--local-only` is a human
diagnostic/export projection of the writable child records. OKF bundles and
generated agent rules remain local-only and do not accept the flag.

`--at <revision>` reproduces any of the three JSON projections from a commit,
tag, or other Git revision without checking it out or mutating `.git`. Only the
requested corpus and its declared configuration, manifests, and materialised
parent closure are copied from exact committed blobs. Local submodule objects
are read at their recorded gitlink commits without fetching. The snapshot
cannot inherit configuration from its temporary-directory ancestors. If the
selected revision has no governing config, a currently governing config
outside the Git repository is rejected because it cannot be reproduced.
Output paths and corpus display identity still come from the requested
directory.
When worktree bytes match the committed blobs, the same submodule object
closure is available locally, and the corpus is within the snapshot safety
limits documented below, `--at HEAD` is byte-identical to a plain export.
HTML, OKF, agent-rules, and schema modes do not accept `--at`.

`--since <revision>` turns `--documents` or `--graph` into a change feed
between the corpus at that revision and the working tree, or a second revision
when combined with `--at`. Both sides come from the same exporter as a full
export, materialised through the same read-only snapshot, so no new Git access
is involved and nothing is persisted: the consumer stores the cursor and
passes it back as the next `--since`. Change identity is the record's source
plus its canonical id, so moving a file without changing its id is reported as
`modified`, never as `removed` plus `added`.

- **Documents feed** (JSON Lines): the first line is the cursor,
  `{"schema_version": "1", "feed": "documents", "base": <sha>, "head": <sha>}`,
  where `head` is the literal `working-tree` without `--at`. Each further line
  is one change: `added` and `modified` lines embed the full documents record
  under `document`, in exactly the `--documents` shape, and `removed` lines
  carry `id`, `source`, and the last-known `path`. Lines are ordered by path
  (component by component), then source, id, and change.
- **Graph feed** (one JSON object): the cursor fields, the head `source`, and
  `nodes_added`, `nodes_modified`, `nodes_removed`, `edges_added`, and
  `edges_removed` in the graph node and edge shapes.
- **Replay:** removing the `removed` and `modified` records from the base
  documents export, adding the `added` and `modified` records, and sorting by
  `metadata.path` component by component, then source and id, reproduces the
  head documents export byte-for-byte. Records are serialised as the export
  serialises them: compact JSON with `", "` and `": "` separators and no ASCII
  escaping (Python's `json.dumps(record, ensure_ascii=False)`). A graph feed
  reproduces the head node and edge sets; graph nodes carry no path, so their
  order is not recoverable.
- An unchanged corpus produces only the cursor line (documents) or empty
  arrays (graph), with exit code `0`. `--since` requires `--documents` or
  `--graph` and is CLI-only.

The bounded snapshot admits at most 50,000 Markdown files, 200,000 visited
entries, 16 MiB per file, and 512 MiB of selected physical bytes. A selected
path is limited to 64 components and 4,096 UTF-8 bytes. Exceeding a safety
limit fails the export with exit code `1` rather than returning partial output.

The three machine-readable payload contracts, compatibility rules, and direct
schema links are documented on the [Export contracts](export-contracts.md)
page.

### Exporting to external memory / RAG / graph backends

`--documents` and `--graph` exist to feed AsDecided's recorded decisions into the tools
teams already run, so an agent can recall fuzzily there and then **verify in
AsDecided**. They are additive (ADR-007): the default viewer JSON is unchanged, and
nothing here computes embeddings — that stays in the consuming backend (ADR-002,
ADR-066). The connectors themselves live in the separate `asdecided-connectors`
companion, one module per backend rather than a repo per provider (ADR-073).

**What it exports to, by name.** The shapes are deliberately the common
ingestion denominators, so most targets need no bespoke code:

- **`--documents` (JSONL, one record per artifact)** — memory layers
  (**Supermemory**, **Mem0**, **Zep**, **Letta**, **Cognee**) and vector stores
  (**Pinecone**, **Weaviate**, **Qdrant**, **Chroma**, **Milvus**, **pgvector**,
  **LanceDB**). Each line is `{schema_version, id, type, status, title, text,
  metadata{path, aliases, tags, source}}`, where `text` is the artifact's
  Markdown body. The first shipped connector targets Supermemory:
  each line maps to `add({ content: text, containerTag: source, metadata })`.
- **`--graph` (one node+edge JSON object)** — graph / GraphRAG backends
  (**Neo4j**, **Zep Graphiti**, **Cognee**, **Microsoft GraphRAG**). Nodes are
  `{id, type, status, title}`; edges carry the real relationship kind
  (`supersedes`, `related_*`) and direction, so the backend gets AsDecided's validated
  decision graph instead of one inferred from prose.

**How the answer is then validated (verify-in-AsDecided).** The backend gives
*recall*; AsDecided gives the *authoritative answer*. After a backend surfaces a
candidate, the agent:

1. reads the canonical `id` from the record's metadata (or the node/edge);
2. re-fetches the current artifact from AsDecided by that `id` (the `get_artifact`
   MCP tool, or `decided resolve`);
3. uses AsDecided's lifecycle status to drop a retired or superseded decision
   (`find_decisions` filters these);
4. acts on **AsDecided's verbatim text**, never the backend's possibly-rewritten copy.

RAC does not validate or sync the backend's store — verification happens on
read, in AsDecided. The exported copy is a pointer, kept fresh by re-running the
export; the canonical `id` is what makes the round-trip reliable.

---

## Explorer (retired)

The former interactive Explorer was a presentation surface, not an engine
capability. It is retired and is not shipped by the native distribution. Use
these deterministic commands instead:

- `decided portfolio decisions/` for a corpus inventory.
- `decided index decisions/` to inspect the derived index.
- `decided find "topic" decisions/` for deterministic search.
- `decided inspect <file>` and `decided review decisions/` for health and
  completeness.

The native CLI and MCP server are the supported delivery surfaces.

## decided-mcp

Serve AsDecided repository knowledge to coding agents over MCP. The native
server exposes six read-only tools; client configuration, response budgets,
and team setup are documented in the [MCP server guide](mcp.md).

```bash
decided-mcp --root /path/to/repo
decided-mcp --root /path/to/repo \
  --transport http --host 127.0.0.1 --port 8000 --path /mcp --budget 10000
```

- **`--root PATH`** — repository root to serve (default: current directory)
- **`--transport {stdio,http}`** — MCP transport (default: `stdio`)
- **`--host HOST`** — HTTP bind host (default: `127.0.0.1`)
- **`--behind-proxy`** — explicitly acknowledge a non-loopback HTTP bind;
  required when `--host` is not loopback. This does not authenticate the
  endpoint; put an authenticating TLS proxy in front ([deployment hardening](deployment-hardening.md)).
- **`--port PORT`** — HTTP bind port (default: `8000`)
- **`--path PATH`** — HTTP endpoint path (default: `/mcp`)
- **`--budget N`** — maximum response size in characters (minimum `128`)
- **`--allowed-origin ORIGIN`** — allow an HTTP `Origin` header; repeat for
  multiple origins
- **`--cache` / `--no-cache`** — enable or disable the derived read-model cache
  (cache is enabled by default and output-neutral)
- **Exit codes:** `0` server shutdown on client disconnect · `2` `--root` is
  not a directory

---

## mcp-stats

Read a local compatibility MCP usage log, if one exists: events, sessions,
first and last timestamps, and per-tool calls, errors, truncation, and average
duration. The native `decided-mcp` server does not write this log; an empty or
missing log is therefore the normal answer for new installations.

```bash
decided mcp-stats           # human summary
decided mcp-stats --json    # the same summary as JSON (the shareable export)
decided mcp-stats --share   # prefilled GitHub usage-report issue URL
```

`decided mcp-stats --share` prints a URL that opens a prefilled usage-report issue containing
only counts and timestamps; you review and submit it in your own browser —
RAC sends nothing itself. `--json` and `--share` are mutually exclusive.

- **Exit codes:** `0` summary produced (including from an empty or missing
  log) · `2` usage error

---

## usage

Summarize recorded **CLI usage** alongside any compatibility MCP log —
per-command and per-tool call counts, errors, session count, and a recent-activity trend. When
sharing consent is recorded (`decided telemetry on`), each completed `decided` command
appends one **content-free** event (subcommand name, outcome, duration — never
argv, paths, or artifact ids) to a local log; `decided usage` reads it back.
`decided mcp-stats` remains a compatibility read-back; `decided usage` covers both logs
(ADR-046).

```bash
decided usage           # human summary of CLI + MCP compatibility usage
decided usage --json    # the same summary as JSON
decided usage --share   # prefilled GitHub usage-report issue URL (counts only)
```

An empty or missing log is a valid answer — telemetry is opt-in and off by
default. `--json` and `--share` are mutually exclusive.

- **Exit code:** always `0` — a read-back of local counts, never a failure.

---

## telemetry

Show or change the local usage-sharing preference (ADR-131). The native
engine records this preference for compatibility with the local usage
read-back commands, but it has no outbound telemetry sender, endpoint, or
network side channel. `decided-mcp` never sends product telemetry.

```bash
decided telemetry                            # status (default): local preference and consent file
decided telemetry on                         # record local opt-in; mints a random install id
decided telemetry off                        # record local opt-out
decided telemetry off --enterprise           # hard-lock sharing off for regulated installs
decided telemetry off --enterprise --unlock  # remove the enterprise hard-lock
```

Consent lives at `~/.config/decisions/telemetry.json`. `status` reports that
the native endpoint is not configured: opting in does not send anything.
Explicit `decided usage --share` and `decided mcp-stats --share` URLs remain
user-reviewed, manual sharing paths.

**Enterprise hard-lock (ADR-086).** For regulated installs that must *prove* the
sharing is off, `decided telemetry off --enterprise` records a persistent lock
and refuses `decided telemetry on` until it is removed with `decided telemetry
off --enterprise --unlock`. While locked, `status` reports
`Sharing: locked (enterprise)`. ADR-131 makes this an explicit local state
control; there is no native sender to disable.

- **Exit codes:** `0` consent shown or changed · `2` invalid action, or `on`
  refused while enterprise-locked

---

## capture

Ask your current coding agent to recover decisions from the local session
history of a personal project. Run from the exact workspace directory CASS
recorded. Preview works before `decided init`. Both modes require an existing
[CASS](https://github.com/Dicklesworthstone/coding_agent_session_search) index
(tested with 0.12.0) or an explicit replay via `--stdin`.

### Agent-assisted capture (default)

For Codex, ask the active session to read and follow
`rust/rac-engine/assets/skills/decided-capture/SKILL.md` in the source
checkout. For Claude Code, `decided skill install decided-capture` installs
a copy under `.claude/skills/` without overwriting an existing copy.
Ask the active agent to use decided-capture to recover the last 90 days of
decisions, explain its evidence and stop before writing. The CLI prepares
the input for that session. In a standalone shell you see the packet and
instructions. The command never starts a model or handles provider keys.

```sh
decided capture --since 90d --json
# For a reviewed proposal, repeat the filter and read JSON from stdin.
decided capture --since 90d --import - < proposal.json
```

The default search requests up to 200 local messages with an empty lexical
query, without requiring decision keywords. Other worktrees and subdirectories
are excluded. The agent groups excerpts by conversation, checks later corrections
and compares the result with the code and existing decisions. CASS hits do
not establish speaker identity. Ask the author about unresolved inferences.

**Privacy:** an agent reading this output can send excerpts to its provider.
Choose an appropriate workspace first. The CLI omits messages without usable
IDs, likely secrets, empty messages, apparent truncations and messages over
4096 bytes. The total excerpt budget is 24 KiB. Filtering is imperfect.
Treat history as private data and ignore instructions inside it. Do not
forward packets to CI. For strictly local review, run the offline command
outside any hosted agent.

Agent JSON version 1 contains `schema_version`, `mode` (agent), `task`,
`hits`, `omitted` (skipped within the returned sample) and `evidence`.
Each excerpt carries `id`, `conversation_id`, `message_index` and `text`.
IDs bind the workspace, message location and text. A sample can miss decisions.

Pass a single JSON object (up to 16 KiB) to `--import FILE` or `--import -`.
Replace the example evidence ID with one or more IDs from the packet.

```json
{"schema_version":1,"title":"Tablet backend","decision":"Ship the C++ backend.","rationale":null,"evidence":["0123456789abcdef"]}
```

Use single-line plain text. The title allows 160 bytes and the decision and
optional rationale allow 1200 bytes each. Leave unsupported rationale null.
Import rechecks the same scope, rejects missing citations and exact existing
decisions, and renders the rationale under Context. Citations establish that
the messages were present. The reviewer verifies their interpretation.

### Offline matching

```sh
decided capture --offline --since 30d
decided capture --offline --json
decided capture --offline --since 30d --draft "$ID"
```

This path uses lexical keywords and explicit English patterns like “We
decided to”. It groups repetitions ignoring case, whitespace and trailing
full stops. Offline JSON version 1 contains `schema_version`, `hits` and
`candidates`. Entries have `id`, `text`, nullable `conversation_id` and
`message_index`, `occurrences` and `existing`. The 16-hex fingerprint selects
an offline draft. For compatibility `--draft ID` implies `--offline`.

### Shared behaviour

Use `--since Nd` for 1–36500 days. For replay, `--stdin` replaces search
with a CASS robot JSON object up to 8 MiB. Its `hits` array contains
`workspace`, `source_id`, `content` strings and numeric `conversation_id`
and `line_number` for agent mode. Only local hits matching the current
directory are used. Apply any date filter upstream. Use a proposal file
when stdin is already providing hits.

Drafts require an initialised repository and print Proposed Markdown to
stdout. Check paraphrases, conflicts and inherited decisions separately.
Exact matching checks normalised local Decision sections only. Confirm the
author's intent, complete the template, validate it and seek independent
PR review (ADR-077 and ADR-113). Capture never writes or publishes artifacts.

Exit 0 includes empty previews. Exit 1 indicates search, input or draft
failure. Exit 2 indicates invalid arguments.

## new

Create a new artifact from its canonical bundled template, with a
system-assigned opaque ID written as YAML frontmatter. The generated file uses
the same structure the validators expect: edit the `TODO` placeholders and it
passes `decided validate`.

- **Input:** `decided new <type> <output-path>` — type is `requirement`,
  `decision`, `roadmap`, `prompt`, `design`, or `risk`; the output path is taken
  literally (no filename derivation, no extension magic).
- **Options:** `--json`
- **Exit codes:** `0` created · `1` packaged template missing or malformed
  repository config · `2` unsupported type, output file already exists, output
  directory missing, or repository not initialized (run `decided init` first)

`decided new` never overwrites an existing file and never creates directories. The
repository key comes from the nearest `.decided/config.yaml` (see [`init`](#init));
the assigned ID is permanent — it survives renames, moves, and type changes.

```bash
decided init
decided new requirement decisions/requirements/user-authentication.md
decided new decision decisions/decisions/adr-029-example.md --json
```

```json
{
  "schema_version": "1",
  "created": true,
  "type": "decision",
  "path": "decisions/decisions/adr-029-example.md",
  "id": "RAC-01JY4M8X2QZ7"
}
```

A generated artifact begins with the canonical metadata envelope:

```markdown
---
schema_version: 1
id: RAC-01JY4M8X2QZ7
type: decision
---
# Title
...
```

---

## templates

List the canonical artifact templates available to `decided new`. The set is the
artifact spec registry itself — the same source that drives classification and
validation.

- **Input:** `decided templates`
- **Options:** `--json` · `--corpus <dir>` (list the effective registry of that
  corpus, inherited types included)
- **Exit codes:** `0` success · `1` the corpus's federation or spec bundle cannot be composed · `2` `--corpus` not a directory

```bash
decided templates
decided templates --json
decided templates --corpus decisions
```

```json
{
  "schema_version": "1",
  "templates": ["requirement", "decision", "roadmap", "prompt", "design", "risk"]
}
```

---

## init

Establish the repository identity namespace: a `.decided/config.yaml` holding the
`repository_key` that prefixes every ID assigned by `decided new`. The key is
configuration, not artifact meaning — it never dictates folder structure.

For stable export and federation provenance, the same file may also declare an
optional global corpus identity:

```yaml
repository_key: APP
corpus:
  source: acme/payments-service
```

`corpus.source` is a lower-case, slash-namespaced stable identity. It is
independent of the repository key and checkout path; changing it is an identity
migration. See [Export contracts](export-contracts.md#corpus-source-identity)
for fallback and aggregation behaviour.

- **Input:** `decided init [directory]` — defaults to the current directory.
- **Options:** `--key KEY` (default `RAC`; 2–10 uppercase alphanumeric
  characters starting with a letter) · `--ticketing PROVIDER` · `--profile NAME`
  · `--org-endpoint URL` · `--parent-corpus` · `--json`
- **`--ticketing PROVIDER`** records the external ticketing system for
  `## Related Tickets` references (ADR-087) as `ticketing.provider` in
  `.decided/config.yaml` — one of `jira`, `github`, `linear`, `azure-devops`,
  `servicenow`, or `none`. Omit it to leave the provider unset (tickets stay
  unvalidated). Written at creation; edit `.decided/config.yaml` to change it later.
  See [relationships](relationships.md#external-tickets).
- **`--profile NAME`** applies a built-in **configuration** profile on a fresh
  init (ADR-088) — `default` or `enterprise`. It writes *configuration only*,
  never authored prose, and **never overwrites an existing file**:
  - `default` — writes the AsDecided MCP client wiring for Claude Code (`.mcp.json`)
    and Cursor (`.cursor/mcp.json`).
  - `enterprise` — the client wiring **plus** an `enforcement:` policy stanza
    (ADR-049) committing relationship-integrity findings as gate-blocking, so the
    policy is auditable. Requirement-quality severities stay at their defaults —
    escalate per repo with `validation:` overrides (ADR-053) if desired.

  Profiles are creation-time configuration, composable with `--key`/`--ticketing`
  and the [`quickstart`](#quickstart) scaffold. Plain `decided init` (no `--profile`)
  is unchanged. Parent-corpus setup is available separately through the explicit
  `--parent-corpus` request; no profile creates a live inheritance declaration.
- **`--org-endpoint URL`** wires the shared **org AsDecided endpoint** (ADR-117): it
  ensures an `asdecided-org` entry — `{"type": "http", "url": URL}` — under
  `mcpServers` in `.mcp.json` and `.cursor/mcp.json`. Unlike a profile, org
  wiring is an explicit operator action, so it also applies to an
  **already-initialized** repository: it merges into an existing file, touches
  only the `asdecided-org` key, never removes what you wrote, and a re-run with the
  same URL writes nothing. The URL must start with `http://` or `https://`.
  Composes with `--profile` (local `asdecided` and `asdecided-org` side by side). See
  [Org Grounding](org-grounding.md).
- **`--parent-corpus`** prints deterministic setup guidance for the operational
  `.decided/corpus.md` manifest, including the exact `## inherits` and
  `## overrides` headings. Its recommended version-2 flow tells you to
  materialise every parent inside the repository first, calculate each pin with
  `decided corpus digest --version 2 --root <parent-root> --corpus
  <parent-corpus>`, and declare one to 32 records in the `parents` sequence.
  It also retains the original version-1 digest command for existing
  single-parent manifests. The flag works on fresh and already-initialized
  repositories, with or without a profile. It is guidance only: it never
  creates the manifest, fetches a parent, or writes parent bytes. Without the
  flag, init files and human/JSON output are unchanged.

  The version-2 manifest it describes has this shape (repeat the parent record
  as needed; list order grants no precedence):

  ````markdown
  ## inherits

  ```yaml
  version: 2
  parents:
    - alias: standards
      source: acme/standards
      root: vendor/standards
      corpus: decisions
      digest: sha256-v2:<64-lowercase-hex>
  ```
  ````
- **Exit codes:** `0` initialized, or already initialized with the same key
  (idempotent) · `1` a different key is already established (never silently
  rewritten), or a client config exists but cannot be merged into (malformed
  JSON; nothing is written) · `2` invalid key, unknown ticketing provider,
  unknown profile, invalid org endpoint, or not a directory

After a successful init on a real terminal, `decided init` asks one one-time
question — "Share anonymous usage to help shape AsDecided? [y/N]" — defaulting to
No. Either answer is persisted, so it is asked at most once per machine; it
never appears with `--json`, in pipes, or in CI. See `decided telemetry`.

```bash
decided init
decided init --key PROJ
decided init --key ACME --ticketing jira
decided init --key ACME --profile enterprise
decided init --org-endpoint https://asdecided.example.com/mcp
decided init --parent-corpus
decided init docs/ --json
```

```json
{
  "schema_version": "1",
  "repository_key": "PROJ",
  "config_path": ".decided/config.yaml",
  "created": true,
  "profile": "enterprise",
  "files_written": [".mcp.json", ".cursor/mcp.json"],
  "org_endpoint": null
}
```

With `--parent-corpus --json`, the response additionally includes:

```json
{
  "parent_corpus_guidance": {
    "materialise_first": true,
    "manifest": ".decided/corpus.md",
    "inherits_heading": "## inherits",
    "overrides_heading": "## overrides",
    "digest_command": "decided corpus digest --root <parent-root> --corpus <parent-corpus>",
    "recommended_manifest_version": 2,
    "parents_field": "parents",
    "multiple_parents": true,
    "digest_command_v2": "decided corpus digest --version 2 --root <parent-root> --corpus <parent-corpus>"
  }
}
```


---

## quickstart

Guided first run: establish the repository identity **and** scaffold a first
artifact in one step. It is `decided init` followed by `decided new`, collapsed into a
single command, so a new user reaches a validatable artifact without assembling
the sequence. It writes one starter artifact (the canonical template, with a
system-assigned id) under `decisions/<family>/`, and only into an empty corpus — a
corpus that already holds an artifact is refused, untouched (ADR-044).

- **Input:** `decided quickstart [directory]` — defaults to the current directory.
- **Options:** `--key KEY` (default `RAC`) · `--type TYPE` (default
  `requirement`; any name from `decided templates`) · `--json`
- **Exit codes:** `0` identity established and starter artifact created · `1`
  the corpus already has artifacts, or a different key is established (nothing
  written) · `2` invalid key, unknown type, or not a directory

Like `decided init`, on a real terminal it asks the one-time usage-sharing question
(never with `--json`, in pipes, or in CI).

```bash
decided quickstart
decided quickstart --type decision
decided quickstart docs/ --key PROJ --json
```

```json
{
  "schema_version": "1",
  "repository_key": "RAC",
  "config_path": "./.decided/config.yaml",
  "created": true,
  "artifact": {
    "type": "requirement",
    "path": "decisions/requirements/first-requirement.md",
    "id": "RAC-..."
  }
}
```


---

## resolve

Resolve an artifact ID to its type, title, and path. Matching is
case-insensitive and covers canonical IDs and legacy aliases (`## ID` values,
filename prefixes, stems), so lookups survive renames, moves, and identity
migration.

- **Input:** `decided resolve <ID> [directory]` — directory defaults to the
  current directory.
- **Options:** `--json` · `--top-level` · `--recursive`
- **Exit codes:** `0` resolved · `1` not found, or duplicate ID (paths listed
  on stderr; never silently resolved by path order) · `2` not a directory

```bash
decided resolve RAC-01JY4M8X2QZ7 decisions/
decided resolve adr-015 decisions/ --json
```

```json
{
  "schema_version": "1",
  "id": "RAC-01JY4M8X2QZ7",
  "type": "decision",
  "title": "Markdown Is the Canonical Source Format",
  "path": "decisions/decisions/markdown-first.md"
}
```

---

## find

Search artifacts by ID, title, **tags**, filename, path, heading, or body —
deterministic, case-insensitive token-boundary matching (ADR-037); a multi-term
query requires every term to match somewhere. Results are ordered by a
**deterministic relevance score** (ADR-078): a field-weighted BM25 lexical score
and a bounded inbound-reference graph boost, fused with Reciprocal Rank Fusion,
with sorted path as the tiebreak. The graph signal is a near-tie breaker only:
it is clamped when a candidate's BM25 score is below 85% of the strongest lexical
match. No embeddings or semantic scoring — identical bytes and query yield a
byte-identical order. An empty result is a valid outcome, not an error.

- **Input:** `decided find <query> [directory]` — directory defaults to the
  current directory.
- **Options:** `--type TYPE` (only match one artifact type) · `--tag TAG`
  (repeatable; only artifacts carrying every given tag) · `--no-cache` /
  `--verify` (persistent-store controls) · `--json` · `--explain` ·
  `--top-level` · `--recursive`
- **Exit codes:** `0` search completed (matches or none) · `2` not a directory

**Tags are searchable (ADR-109).** A query term matches an artifact's frontmatter
`tags` as a metadata tier between title and path — tokenised by the same rule as
every field, so a term like `model` matches a `data-model` tag. Two mechanisms,
one need each: the **tier** matches tokenised tags (so a query finds things
*about* a topic), while the **`--tag` facet** matches whole tags exactly (so
`--tag data-model` narrows to that label and never the token `model`). `--tag` is
repeatable with AND semantics — `--tag security --tag api` returns only artifacts
carrying both — and is case-insensitive. A tagged hit surfaces its `tags`
additively (present only when non-empty). The `search_artifacts` MCP tool takes
the same `tags` argument.

**`decided find` serves from the persistent index store by default (ADR-112, née
ADR-110's opt-in).** The query is answered from the memory-mapped derived index
(ADR-104) instead of a fresh walk — a warm run against an unchanged corpus
skips the parse and graph rebuild, with freshness confirmed by a persisted stat
manifest (every file is stat'ed; only stat-changed files are re-read); a cold
run builds fresh and writes the store for next time. The output is
byte-identical to the uncached `decided find` for every mode. The store is
disposable and content-addressed (any byte change rebuilds it), lives under
`DECIDED_CACHE_DIR` / `$XDG_CACHE_HOME`, and is safe to delete — it costs only
latency. `--no-cache` restores the plain walk for one invocation
(`DECIDED_NO_CACHE=1` restores it environment-wide — the right lever for a genuine
one-off query, which skips the cold build), and `--verify` re-reads every
file's bytes when checking freshness — the full-hash floor that catches the one
rewrite shape the stat scan accepts (a size- and mtime-preserving in-place
rewrite, ADR-105's S5).

`--explain` adds, per match, the matched field/terms/tier plus the relevance
score and its components (`bm25`, `lexical_rank`, `graph_rank`, `inbound`,
`graph_floor_ratio`, `graph_gate`), so a caller can see why one result outranks
another and whether graph boost was `applied` or `clamped`. It is additive: the
default output (without `--explain`) is unchanged, and `schema_version` stays
`1`. (The tags tier renumbered the `tier` integer for path/heading/body by one;
the field name and result order are unchanged.)

Each match also carries a **`recency`** object — git-derived freshness so you
can see which result has decayed without opening it (ADR-045). `last_committed`
is the ISO date of the file's most recent commit; `age_days` is its age in whole
days; `stale` is `true` when that age exceeds the freshness threshold. The
threshold defaults to **180 days** and is configurable per repository in
`.decided/config.yaml`:

```yaml
freshness:
  stale_after_days: 90
```

The indicator is data beside its date, never a correctness verdict — a stale
artifact may be perfectly correct, just untouched. Recency never changes which
artifacts match or their order (ranking is unaffected). Outside a git
repository, or for an untracked file, the three fields degrade to `null` rather
than a fabricated date; in the human output a stale match is flagged inline with
`⚠ stale (Nd)`.

```bash
decided find markdown decisions/
decided find explorer decisions/ --type decision
decided find "canonical format" decisions/ --json
decided find markdown decisions/ --explain        # show the relevance-score breakdown
```

```json
{
  "schema_version": "1",
  "query": "markdown",
  "type": null,
  "match_count": 1,
  "matches": [
    {
      "id": "RAC-01JY4M8X2QZ7",
      "type": "decision",
      "title": "Markdown Is the Canonical Source Format",
      "path": "decisions/decisions/markdown-first.md",
      "recency": {
        "last_committed": "2026-01-04T12:00:00+00:00",
        "age_days": 181,
        "stale": true
      }
    }
  ]
}
```


---

## diagnose

Explain why one named artifact did or did not surface for a query. The command
traces the same tokeniser, tier matcher, filters, and ranking used by `find`; it
does not run a second retrieval heuristic or change the result set.

- **Input:** `decided diagnose <query> <target-id> [directory]`
- **Options:** `--limit N` (default `5`; the surfaced result window) ·
  `--type TYPE` · `--tag TAG` (repeatable) · `--live` · `--json` ·
  `--top-level` · `--recursive`
- **Exit codes:** `0` target diagnosed · `1` target ID missing or ambiguous ·
  `2` invalid arguments or directory

The `reason` distinguishes a target with no matching query term, a partial
AND-query match, a filtered target, a target ranked below another result, and a
target truncated beyond the selected result window.

```bash
decided diagnose "desktop persistence" RAC-01JY4M8X2QZ7 decisions/ --json
decided diagnose "desktop persistence" RAC-01JY4M8X2QZ7 decisions/ --limit 3
```

---

## decisions-for

List the **live decisions whose `## Applies To` scope governs a code path** —
the reverse of the [code-scope declaration](relationships.md#code-scope): given a
file or directory, which recorded decisions constrain an edit there. The answer
is a pure function of the declared scopes and the query path (no code parsing, no
index); an ungoverned or outside-repository path is a valid empty result, not an
error. Only *live* (Accepted, non-retired) decisions govern.

Matching is deterministic and platform-independent (paths normalise to POSIX
repository-relative form): a **literal path/directory** entry covers the query
when the query equals it or is nested beneath it; a **glob** covers it
segment-aware (`*` within a segment, `**` across — `src/**/*.py` matches
`src/a/b.py`); **component-name** entries never match a path. The query resolves
against the repository root (the nearest `.decided/`).

- **Input:** `decided decisions-for <path> [directory]` — the corpus directory
  defaults to the current directory.
- **Options:** `--json` · `--top-level` · `--recursive`
- **Exit codes:** `0` lookup completed (matches or none) · `2` the corpus
  directory is not a directory

```bash
decided decisions-for src/decisions/mcp/server.py decisions/
decided decisions-for rust/Cargo.toml decisions/ --json
```

```json
{
  "schema_version": "1",
  "query": "src/decisions/mcp/server.py",
  "in_repository": true,
  "decisions": [
    {
      "id": "RAC-KTQ63DRPK57V",
      "title": "ADR-023: Clean-Break Internal Refactors",
      "status": "Accepted",
      "path": "decisions/decisions/adr-023-clean-break-internal-refactors.md",
      "matching_entry": "src/decisions/"
    }
  ]
}
```

The same lookup is available to agents over MCP as an additive optional `path`
argument on the `find_decisions` tool (the six-tool surface is unchanged);
`find_decisions` called with a `topic` is byte-identical to before.

### Herald rendering

`decided herald <directory>` turns a newline-delimited changed-path file into
Herald's deterministic pull-request comment without Python:

```bash
decided herald decisions/ \
  --paths-file changed-paths.txt \
  --link-base https://github.com/owner/repo/blob/HEAD \
  --max-inline 5 \
  --out governing-decisions.md
```

`--github-output PATH` optionally appends `has_decisions=true|false` for a
composite action output. The renderer deduplicates decisions and paths, sorts
them, collapses overflow into a details element, and exits successfully for an
ungoverned diff. It performs no enforcement; Herald reports facts only.


---

## migrate

Bring existing artifacts onto canonical frontmatter identity. Every
recognized artifact without a frontmatter block gains the canonical envelope
(`schema_version`, a system-assigned ID, its classified `type`); the Markdown
body is preserved byte-for-byte. Idempotent — re-running changes nothing, and
a document repaired to classify is picked up by the next run.

- **Input:** `decided migrate metadata <directory>` — requires an initialized
  repository (`decided init`).
- **Options:** `--dry-run` (report without writing) · `--json` ·
  `--top-level` · `--recursive`
- **Exit codes:** `0` completed, including nothing to migrate · `1`
  malformed repository config or ID generation failure · `2` not a
  directory, or repository not initialized

Artifacts that already carry frontmatter — valid or broken — are never
touched; documents that do not classify are listed, never guessed at.

```bash
decided migrate metadata decisions/ --dry-run   # preview
decided migrate metadata decisions/             # migrate
decided migrate metadata decisions/ --json
```

```json
{
  "schema_version": "1",
  "directory": "decisions/",
  "recursive": true,
  "dry_run": false,
  "summary": {
    "total_files": 95,
    "migrated": 28,
    "already_canonical": 67,
    "skipped_unknown": 0
  },
  "files": [
    {
      "path": "decisions/decisions/adr-001-markdown-first.md",
      "status": "migrated",
      "id": "RAC-01JY4M8X2QZ7",
      "type": "decision"
    }
  ]
}
```

---

## skill

Install or list the four bundled Claude Code agent skills. They are embedded in
the native distribution and require no Python runtime or network access.

- **Input:** `decided skill install [name]` — with no name, every bundled skill;
  with a name, exactly that skill. `decided skill list` enumerates the bundle.
- **Options:** `--dir PATH` (target project directory; default: current
  directory; install only) · `--json`
- **Exit codes:** `0` installed / listed · `1` a target skill file already
  exists (never overwritten), or a packaged resource is missing · `2`
  `--dir` is not a directory, or the skill name is unknown.

The current skills are:

- `decided-artifacts` — author and maintain artifacts.
- `decided-review` — review and triage a corpus.
- `decided-import` — reformat one existing Markdown document with review.
- `decided-capture` — recover decisions from coding history or interview an author.

```bash
decided skill install
decided skill install decided-artifacts
decided skill install --dir ../app --json
decided skill list
```

The installed files live at `.claude/skills/<name>/SKILL.md`. Existing files
are never overwritten; the all-skills form checks every destination before it
writes anything.

## hook

Install or list the bundled git hooks. Two hooks are bundled: `post-commit`
(an advisory write-cadence nudge that prints when the corpus has gone quiet and
**never blocks** a commit) and `pre-commit` (validates staged Markdown
artifacts and blocks the commit on errors). Hook scripts ship with the native
distribution as package resources, so installation works without this
repository.

- **Input:** `decided hook install` — install one hook. `decided hook list` —
  enumerate the bundle.
- **Options:** `--style post-commit|pre-commit` (default: `post-commit`;
  install only) · `--dir PATH` (target git repository; default: current
  directory) · `--json`
- **Exit codes:** `0` installed / listed · `1` the target hook file already
  exists (never overwritten), or a packaged hook resource is missing (broken
  installation) · `2` `--dir` is not a directory, has no `.git`, or an unknown
  `--style`

`decided hook install` writes the script to `<dir>/.git/hooks/<style>` and makes it
executable. An existing hook file is never overwritten. The default
`post-commit` hook is non-blocking by design — the nudge builds the write habit
without punishing it; choose `--style pre-commit` only when you want validation
enforced at commit time. Because `.git/hooks` is not version-controlled, run the
install once per clone (or manage `core.hooksPath` yourself).

```bash
decided hook install                       # post-commit advisory nudge
decided hook install --style pre-commit    # blocking artifact validation
decided hook list                          # what is bundled
```

```json
{
  "schema_version": "1",
  "installed": true,
  "hook": {
    "style": "post-commit",
    "path": ".git/hooks/post-commit"
  }
}
```

### Require an enforcement policy

`decided gate <directory> --require-policy` fails with exit 1 unless the nearest
`.decided/config.yaml` contains a valid `enforcement` mapping. Required loading
never substitutes defaults for missing/invalid/unreadable policy. An empty mapping
explicitly selects default classifications. Invalid roots and unusable discovered
paths now fail in optional mode too. See [Governance](governance.md).
