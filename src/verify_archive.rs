//! The archive read-back verifier (`--verify-archive`): checks an exported archive from the archive alone.
//!
//! It starts at the root `folder.json`, follows `children`, reads every `metadata.json`, and checks
//! what the files say against each other and against the files on disk: closed-list values
//! (`vocab.rs`), the status rules of schema section 8, every recorded file by size and SHA-256,
//! `content_sha256` (recomputed here from the JSON, independently of the writer's types), entries
//! missing from a `folder.json`, and the root `counts` against counts re-derived from the tree.
//! It never reads the source, writes nothing, and prints counts only: no name, path or value from
//! the archive is printed, and a violation is located by its position among the `children`.
//!
//! What it does not prove: that the archive matches its source, or that `message.md` matches its
//! `metadata.json` (no hash of `message.md` is recorded). It shares `vocab.rs` with the writer.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use anyhow::{Context, Result, bail};
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::stage::{STAGING_DIR, hash_file, hex};
use crate::vocab::*;

const FOLDER_JSON: &str = "folder.json";
const METADATA_JSON: &str = "metadata.json";
const MESSAGE_MD: &str = "message.md";
const ATTACHMENTS_DIR: &str = "attachments";
/// The schema version this verifier reads.
const SCHEMA_VERSION: &str = "1.0";
/// The most `verify_archive_at` lines printed.
const MAX_LOCATED: usize = 20;

/// Every class of violation the verifier reports, in the order it prints them. Documented in
/// `docs/cli.md`; a test compares the two.
pub(crate) const VIOLATION_CLASSES: &[&str] = &[
    "file_missing",
    "file_size_mismatch",
    "file_hash_mismatch",
    "file_not_recorded",
    "entry_not_listed",
    "listed_entry_missing",
    "metadata_unparseable",
    "folder_unparseable",
    "schema_version_unsupported",
    "value_outside_vocabulary",
    "status_inconsistent",
    "attachment_count_field_mismatch",
    "content_hash_mismatch",
    "counts_mismatch",
    "export_state_not_finished",
    "staging_left_over",
];

static NULL: Value = Value::Null;

fn get<'a>(value: &'a Value, key: &str) -> &'a Value {
    value.get(key).unwrap_or(&NULL)
}

fn as_str(value: &Value) -> Option<&str> {
    value.as_str()
}

fn is_hex64(text: &str) -> bool {
    text.len() == 64
        && text
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// A file name taken from a record must be one plain component.
fn is_plain_name(name: &str) -> bool {
    !name.is_empty()
        && name != "."
        && name != ".."
        && !name.contains('/')
        && !name.contains('\\')
        && !name.contains('\0')
}

/// A string from the archive that may be printed: short, and made of version-like characters.
fn printable_token(text: &str) -> String {
    if !text.is_empty()
        && text.len() <= 32
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-' || b == b'+' || b == b'_')
    {
        text.to_string()
    } else {
        "unrecognized".to_string()
    }
}

// -----------------------------------------------------------------------------
// The content hash, recomputed from the JSON (schema section 9)
// -----------------------------------------------------------------------------

fn j_str(value: &Value) -> String {
    match value {
        Value::String(text) => serde_json::to_string(text).unwrap_or_else(|_| "null".to_string()),
        _ => "null".to_string(),
    }
}

fn j_num(value: &Value) -> String {
    match value {
        Value::Number(n) if n.is_i64() || n.is_u64() => n.to_string(),
        _ => "null".to_string(),
    }
}

fn j_address_fields(value: &Value) -> String {
    format!(
        "\"display_name\":{},\"address_type\":{},\"email_address\":{},\"smtp_address\":{}",
        j_str(get(value, "display_name")),
        j_str(get(value, "address_type")),
        j_str(get(value, "email_address")),
        j_str(get(value, "smtp_address")),
    )
}

fn j_address(value: &Value) -> String {
    if value.is_object() {
        format!("{{{}}}", j_address_fields(value))
    } else {
        "null".to_string()
    }
}

/// The `content_sha256` of a message's own `metadata.json`, or `None` when the message was not
/// read (`body`, `envelope` or `attachments` is not present). `embedded` holds, for each
/// attachment record in order, the `content_sha256` found in its embedded message's own file.
pub(crate) fn recompute_content_sha256(
    meta: &Value,
    embedded: &[Option<String>],
) -> Option<String> {
    let body = get(meta, "body");
    let envelope = get(meta, "envelope");
    let attachments = get(meta, "attachments").as_array()?;
    if !body.is_object() || !envelope.is_object() {
        return None;
    }
    let recipients: Vec<String> = get(envelope, "recipients")
        .as_array()
        .map(|list| {
            list.iter()
                .map(|r| {
                    format!(
                        "{{\"kind\":{},{}}}",
                        j_str(get(r, "kind")),
                        j_address_fields(r)
                    )
                })
                .collect()
        })
        .unwrap_or_default();
    let source_forms: Vec<&Value> = get(body, "originals")
        .as_array()
        .map(|list| {
            list.iter()
                .filter(|o| as_str(get(o, "note")) != Some(NOTE_RECOVERED_FROM_RTF))
                .collect()
        })
        .unwrap_or_default();
    let formatted = source_forms.iter().any(|o| {
        matches!(
            as_str(get(o, "file")),
            Some(BODY_HTML_NAME) | Some(BODY_RTF_NAME)
        )
    });
    let forms: Vec<String> = source_forms
        .iter()
        .filter(|o| !(formatted && as_str(get(o, "file")) == Some(BODY_TXT_NAME)))
        .map(|o| {
            format!(
                "{{\"file\":{},\"bytes\":{},\"sha256\":{}}}",
                j_str(get(o, "file")),
                j_num(get(o, "bytes")),
                j_str(get(o, "sha256"))
            )
        })
        .collect();
    let records: Vec<String> = attachments
        .iter()
        .enumerate()
        .map(|(i, a)| {
            let nested = embedded
                .get(i)
                .and_then(|h| h.as_deref())
                .map(|h| serde_json::to_string(h).unwrap_or_else(|_| "null".to_string()))
                .unwrap_or_else(|| "null".to_string());
            format!(
                "{{\"name\":{},\"method_code\":{},\"content_id\":{},\"status\":{},\"bytes\":{},\"sha256\":{},\"message_content_sha256\":{}}}",
                j_str(get(get(a, "name"), "original")),
                j_num(get(a, "method_code")),
                j_str(get(a, "content_id")),
                j_str(get(a, "status")),
                j_num(get(a, "bytes")),
                j_str(get(a, "sha256")),
                nested
            )
        })
        .collect();
    let preimage = format!(
        "{{\"scheme\":\"tsp-content-1\",\"subject\":{},\"internet_message_id\":{},\"envelope\":{{\"sender\":{},\"sent_representing\":{},\"recipients\":[{}],\"recipients_unlisted\":{},\"submit_time_filetime\":{},\"delivery_time_filetime\":{},\"importance\":{},\"sensitivity\":{},\"conversation_topic\":{},\"conversation_index_hex\":{},\"transport_headers\":{}}},\"internet_codepage\":{},\"body_forms\":[{}],\"attachments\":[{}]}}",
        j_str(get(meta, "subject")),
        j_str(get(meta, "internet_message_id")),
        j_address(get(envelope, "sender")),
        j_address(get(envelope, "sent_representing")),
        recipients.join(","),
        j_num(get(envelope, "recipients_unlisted")),
        j_num(get(envelope, "submit_time_filetime")),
        j_num(get(envelope, "delivery_time_filetime")),
        j_num(get(envelope, "importance")),
        j_num(get(envelope, "sensitivity")),
        j_str(get(envelope, "conversation_topic")),
        j_str(get(envelope, "conversation_index_hex")),
        j_str(get(envelope, "transport_headers")),
        j_num(get(body, "internet_codepage")),
        forms.join(","),
        records.join(","),
    );
    Some(hex(Sha256::digest(preimage.as_bytes())))
}

// -----------------------------------------------------------------------------
// The verifier
// -----------------------------------------------------------------------------

/// Counts re-derived from the tree, in the root's `counts` vocabulary.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
struct Derived {
    folders: usize,
    messages: usize,
    messages_failed: usize,
    attachments_extracted: usize,
    attachment_files_not_written: usize,
    embedded_messages_extracted: usize,
    embedded_messages_not_extracted: usize,
}

#[derive(Debug, Default)]
struct Recorded {
    present: bool,
    values: BTreeMap<&'static str, Option<u64>>,
    associated_items_skipped: Option<u64>,
}

/// What a run of the verifier found. Everything in it is a count or a closed-list value.
#[derive(Debug, Default)]
pub(crate) struct Report {
    schema_version: Option<String>,
    tool_version: Option<String>,
    export_state: Option<String>,
    source_kind: Option<String>,
    folders: usize,
    messages: usize,
    messages_complete: usize,
    messages_partial: usize,
    messages_failed: usize,
    embedded_found: usize,
    records_by_status: [usize; 3],
    reasons: BTreeMap<String, usize>,
    attachment_files_checked: usize,
    attachment_bytes_checked: u64,
    body_files_checked: usize,
    foreign_files: usize,
    content_hash_checked: usize,
    derived: Derived,
    recorded: Recorded,
    count_mismatches: Vec<(&'static str, Option<u64>, usize)>,
    violations: BTreeMap<&'static str, usize>,
    located: Vec<(&'static str, String)>,
    tree_sha256: String,
}

impl Report {
    pub(crate) fn violation_total(&self) -> usize {
        self.violations.values().sum()
    }

    /// The report as `key=value` lines.
    pub(crate) fn lines(&self) -> Vec<String> {
        let mut out = vec![
            "inventory=privacy_safe".to_string(),
            "input_kind=archive_verify".to_string(),
        ];
        let token = |name: &str, value: &Option<String>| {
            format!("{name}={}", value.as_deref().unwrap_or("none"))
        };
        out.push(token("archive_schema_version", &self.schema_version));
        out.push(token("archive_tool_version", &self.tool_version));
        out.push(token("archive_export_state", &self.export_state));
        out.push(token("archive_source_kind", &self.source_kind));
        out.push(format!("folders_found={}", self.folders));
        out.push(format!("messages_found={}", self.messages));
        out.push(format!("messages_complete={}", self.messages_complete));
        out.push(format!("messages_partial={}", self.messages_partial));
        out.push(format!("messages_failed={}", self.messages_failed));
        out.push(format!("embedded_messages_found={}", self.embedded_found));
        out.push(format!(
            "attachment_records_extracted={}",
            self.records_by_status[0]
        ));
        out.push(format!(
            "attachment_records_not_extracted={}",
            self.records_by_status[1]
        ));
        out.push(format!(
            "attachment_records_failed={}",
            self.records_by_status[2]
        ));
        for (reason, count) in &self.reasons {
            out.push(format!(
                "verify_archive_attachment_reason reason={reason} count={count}"
            ));
        }
        out.push(format!(
            "attachment_files_checked={}",
            self.attachment_files_checked
        ));
        out.push(format!(
            "attachment_bytes_checked={}",
            self.attachment_bytes_checked
        ));
        out.push(format!("body_files_checked={}", self.body_files_checked));
        out.push(format!("foreign_files={}", self.foreign_files));
        out.push(format!(
            "content_hash_checked={}",
            self.content_hash_checked
        ));
        out.push(format!(
            "content_hash_mismatch={}",
            self.violations.get("content_hash_mismatch").unwrap_or(&0)
        ));
        out.push(format!(
            "plan_counts_mismatch={}",
            self.count_mismatches.len()
        ));
        for (field, recorded, found) in &self.count_mismatches {
            let recorded = recorded.map_or("none".to_string(), |n| n.to_string());
            out.push(format!(
                "verify_archive_count_mismatch field={field} recorded={recorded} found={found}"
            ));
        }
        out.push(format!(
            "associated_items_skipped_recorded={}",
            self.recorded
                .associated_items_skipped
                .map_or("none".to_string(), |n| n.to_string())
        ));
        out.push(format!("verify_archive_tree_sha256={}", self.tree_sha256));
        for class in VIOLATION_CLASSES {
            if let Some(count) = self.violations.get(class) {
                out.push(format!(
                    "verify_archive_violation class={class} count={count}"
                ));
            }
        }
        for (class, position) in &self.located {
            out.push(format!(
                "verify_archive_at class={class} position={position}"
            ));
        }
        out.push(format!(
            "verify_archive_violations={}",
            self.violation_total()
        ));
        out
    }
}

struct Verifier {
    report: Report,
    manifest: Vec<(Vec<String>, [u8; 32])>,
}

impl Verifier {
    fn flag(&mut self, class: &'static str, at: &str) {
        debug_assert!(VIOLATION_CLASSES.contains(&class));
        *self.report.violations.entry(class).or_default() += 1;
        if self.report.located.len() < MAX_LOCATED {
            self.report.located.push((class, at.to_string()));
        }
    }

    /// Hashes a file into the manifest (all files `tsp` wrote are part of the tree hash) and
    /// returns its digest and size, or `None` when it cannot be read.
    fn hash_into_manifest(&mut self, path: &Path, rel: Vec<String>) -> Option<([u8; 32], u64)> {
        let (digest, size) = hash_file(path).ok()?;
        self.manifest.push((rel, digest));
        Some((digest, size))
    }

    /// Reads and parses a JSON file of the archive; the file also enters the tree hash.
    fn read_json(
        &mut self,
        dir: &Path,
        rel: &[String],
        name: &str,
        at: &str,
        unparseable: &'static str,
    ) -> Option<Value> {
        let path = dir.join(name);
        let mut file_rel = rel.to_vec();
        file_rel.push(name.to_string());
        let Ok(bytes) = std::fs::read(&path) else {
            self.flag("file_missing", at);
            return None;
        };
        self.manifest
            .push((file_rel, Sha256::digest(&bytes).into()));
        match serde_json::from_slice::<Value>(&bytes) {
            Ok(value) if value.is_object() => Some(value),
            _ => {
                self.flag(unparseable, at);
                None
            }
        }
    }

    /// Checks a closed-list value; a missing or non-string value is outside the list too.
    fn in_list(&mut self, value: &Value, list: &[&str], at: &str) -> bool {
        let ok = as_str(value).is_some_and(|v| list.contains(&v));
        if !ok {
            self.flag("value_outside_vocabulary", at);
        }
        ok
    }

    /// A list of strings, every one in `list`, and in the list's order when `ordered`.
    fn list_in(&mut self, value: &Value, list: &[&str], ordered: bool, at: &str) {
        let Some(items) = value.as_array() else {
            self.flag("value_outside_vocabulary", at);
            return;
        };
        let mut last = None;
        for item in items {
            let position = as_str(item).and_then(|v| list.iter().position(|l| *l == v));
            match position {
                None => self.flag("value_outside_vocabulary", at),
                Some(p) => {
                    if ordered && last.is_some_and(|l| p <= l) {
                        self.flag("status_inconsistent", at);
                    }
                    last = Some(p);
                }
            }
        }
    }

    fn folder(&mut self, dir: &Path, rel: &[String], at: &str, root: bool) {
        let Some(folder) = self.read_json(dir, rel, FOLDER_JSON, at, "folder_unparseable") else {
            return;
        };
        if as_str(get(&folder, "schema_version")) != Some(SCHEMA_VERSION) {
            self.flag("schema_version_unsupported", at);
            return;
        }
        let expected_kind = if root { KIND_ARCHIVE_ROOT } else { KIND_FOLDER };
        if as_str(get(&folder, "kind")) != Some(expected_kind) {
            if as_str(get(&folder, "kind")).is_some_and(|k| FOLDER_KINDS.contains(&k)) {
                self.flag("status_inconsistent", at);
            } else {
                self.flag("value_outside_vocabulary", at);
            }
        }
        if !root {
            self.list_in(
                get(get(&folder, "directory"), "adjustments"),
                ADJUSTMENTS,
                false,
                at,
            );
        } else {
            self.root_record(get(&folder, "root"), at);
        }

        let children = get(&folder, "children")
            .as_array()
            .cloned()
            .unwrap_or_default();
        let mut listed: BTreeSet<String> = BTreeSet::new();
        for (index, child) in children.iter().enumerate() {
            let child_at = if root {
                index.to_string()
            } else {
                format!("{at}.{index}")
            };
            let kind = as_str(get(child, "kind"));
            let name = as_str(get(child, "directory_name"));
            if !kind.is_some_and(|k| CHILD_KINDS.contains(&k)) {
                self.flag("value_outside_vocabulary", &child_at);
                continue;
            }
            let Some(name) = name.filter(|n| is_plain_name(n)) else {
                self.flag("listed_entry_missing", &child_at);
                continue;
            };
            listed.insert(name.to_string());
            let child_dir = dir.join(name);
            if !child_dir.is_dir() {
                self.flag("listed_entry_missing", &child_at);
                continue;
            }
            let mut child_rel = rel.to_vec();
            child_rel.push(name.to_string());
            if kind == Some(KIND_FOLDER) {
                self.report.folders += 1;
                self.report.derived.folders += 1;
                self.folder(&child_dir, &child_rel, &child_at, false);
            } else {
                self.report.messages += 1;
                self.report.derived.messages += 1;
                self.message(&child_dir, &child_rel, &child_at, false);
            }
        }

        // Entries of the directory that its `folder.json` does not list.
        if let Ok(entries) = std::fs::read_dir(dir) {
            let mut names: Vec<(String, bool)> = entries
                .filter_map(|e| e.ok())
                .map(|e| {
                    (
                        e.file_name().to_string_lossy().into_owned(),
                        e.path().is_dir(),
                    )
                })
                .collect();
            names.sort();
            for (name, is_dir) in names {
                if name == FOLDER_JSON || listed.contains(&name) {
                    continue;
                }
                let path = dir.join(&name);
                if is_dir
                    && (path.join(FOLDER_JSON).is_file() || path.join(METADATA_JSON).is_file())
                {
                    self.flag("entry_not_listed", at);
                } else {
                    self.report.foreign_files += 1;
                }
            }
        }
    }

    fn root_record(&mut self, root: &Value, at: &str) {
        let at = if at.is_empty() { "root" } else { at };
        if !root.is_object() {
            self.flag("value_outside_vocabulary", at);
            return;
        }
        self.report.tool_version = as_str(get(root, "tool_version")).map(printable_token);
        let state = get(root, "export_state");
        if as_str(state) == Some(EXPORT_STATE_IN_PROGRESS) {
            self.flag("export_state_not_finished", at);
        } else {
            self.in_list(state, EXPORT_STATES, at);
        }
        self.report.export_state = as_str(state)
            .filter(|s| EXPORT_STATES.contains(s))
            .map(str::to_string);
        let source = get(root, "source");
        self.in_list(get(source, "kind"), SOURCE_KINDS, at);
        self.report.source_kind = as_str(get(source, "kind"))
            .filter(|s| SOURCE_KINDS.contains(s))
            .map(str::to_string);
        self.in_list(get(source, "sha256_scope"), HASH_SCOPES, at);
        let scope = get(root, "scope");
        self.list_in(
            get(scope, "properties_not_preserved"),
            SCOPE_PROPERTIES_NOT_PRESERVED,
            false,
            at,
        );
        self.list_in(
            get(scope, "items_not_exported"),
            SCOPE_ITEMS_NOT_EXPORTED_PST,
            false,
            at,
        );
        let counts = get(root, "counts");
        self.report.recorded.present = counts.is_object();
        for field in [
            "folders",
            "messages",
            "messages_failed",
            "attachments_extracted",
            "attachment_files_not_written",
            "embedded_messages_extracted",
            "embedded_messages_not_extracted",
        ] {
            self.report
                .recorded
                .values
                .insert(field, get(counts, field).as_u64());
        }
        self.report.recorded.associated_items_skipped =
            get(counts, "associated_items_skipped").as_u64();
    }

    /// Verifies one message directory (top level or embedded). Returns the `content_sha256` the
    /// message's own file records, for its parent's hash.
    fn message(&mut self, dir: &Path, rel: &[String], at: &str, embedded: bool) -> Option<String> {
        let meta = self.read_json(dir, rel, METADATA_JSON, at, "metadata_unparseable")?;
        if embedded {
            self.report.embedded_found += 1;
        }
        if as_str(get(&meta, "schema_version")) != Some(SCHEMA_VERSION) {
            self.flag("schema_version_unsupported", at);
            return None;
        }
        let expected_kind = if embedded {
            KIND_EMBEDDED_MESSAGE
        } else {
            KIND_MESSAGE
        };
        match as_str(get(&meta, "kind")) {
            Some(k) if k == expected_kind => {}
            Some(k) if METADATA_KINDS.contains(&k) => self.flag("status_inconsistent", at),
            _ => self.flag("value_outside_vocabulary", at),
        }
        self.list_in(
            get(get(&meta, "directory"), "adjustments"),
            ADJUSTMENTS,
            false,
            at,
        );
        let status = as_str(get(&meta, "status")).filter(|s| STATUSES.contains(s));
        if status.is_none() {
            self.flag("value_outside_vocabulary", at);
        }
        self.list_in(get(&meta, "status_reasons"), STATUS_REASONS, true, at);
        let reasons: Vec<&str> = get(&meta, "status_reasons")
            .as_array()
            .map(|l| l.iter().filter_map(as_str).collect())
            .unwrap_or_default();
        let recorded_hash = as_str(get(&meta, "content_sha256")).map(str::to_string);

        if !embedded {
            match status {
                Some(STATUS_COMPLETE) => self.report.messages_complete += 1,
                Some(STATUS_PARTIAL) => self.report.messages_partial += 1,
                Some(STATUS_FAILED) => {
                    self.report.messages_failed += 1;
                    self.report.derived.messages_failed += 1;
                }
                _ => {}
            }
        }

        let unread_section = |name: &str| get(&meta, name).is_null();
        let failed = status == Some(STATUS_FAILED);
        let capped = embedded && reasons == [REASON_DEPTH_CAPPED];
        if failed || capped {
            // A record of a message that was not read: nothing but `metadata.json` beside it.
            if failed && reasons != [REASON_MESSAGE_UNREADABLE] {
                self.flag("status_inconsistent", at);
            }
            if capped && status != Some(STATUS_PARTIAL) {
                self.flag("status_inconsistent", at);
            }
            for section in ["body", "envelope", "attachments", "content_sha256"] {
                if !unread_section(section) {
                    self.flag("status_inconsistent", at);
                }
            }
            if failed && !unread_section("attachments_not_extracted") {
                self.flag("status_inconsistent", at);
            }
            if let Ok(entries) = std::fs::read_dir(dir) {
                for entry in entries.filter_map(|e| e.ok()) {
                    if entry.file_name().to_string_lossy() != METADATA_JSON {
                        self.flag("file_not_recorded", at);
                    }
                }
            }
            return None;
        }

        // A message that was read.
        if failed
            || [
                "body",
                "envelope",
                "attachments",
                "attachments_not_extracted",
            ]
            .iter()
            .any(|s| unread_section(s))
        {
            self.flag("status_inconsistent", at);
            return None;
        }
        self.body(&meta, dir, rel, at);
        let message_md = dir.join(MESSAGE_MD);
        let mut md_rel = rel.to_vec();
        md_rel.push(MESSAGE_MD.to_string());
        if self.hash_into_manifest(&message_md, md_rel).is_none() {
            self.flag("file_missing", at);
        }
        for recipient in get(get(&meta, "envelope"), "recipients")
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default()
        {
            self.in_list(get(recipient, "kind"), RECIPIENT_KINDS, at);
        }
        let embedded_hashes = self.attachments(&meta, dir, rel, at);

        // The record of what was not extracted.
        let records = get(&meta, "attachments")
            .as_array()
            .cloned()
            .unwrap_or_default();
        let not_extracted = records
            .iter()
            .filter(|a| as_str(get(a, "status")) != Some(ATTACHMENT_EXTRACTED))
            .count();
        if get(&meta, "attachments_not_extracted").as_u64() != Some(not_extracted as u64) {
            self.flag("attachment_count_field_mismatch", at);
        }
        let has_reason = reasons.contains(&REASON_ATTACHMENTS_NOT_EXTRACTED);
        if has_reason != (not_extracted > 0) {
            self.flag("status_inconsistent", at);
        }
        match status {
            Some(STATUS_COMPLETE) if !reasons.is_empty() || not_extracted > 0 => {
                self.flag("status_inconsistent", at)
            }
            Some(STATUS_PARTIAL) if reasons.is_empty() => self.flag("status_inconsistent", at),
            _ => {}
        }

        // The content hash.
        self.report.content_hash_checked += 1;
        let computed = recompute_content_sha256(&meta, &embedded_hashes);
        match (&recorded_hash, &computed) {
            (Some(recorded), Some(computed)) if is_hex64(recorded) && recorded == computed => {}
            _ => self.flag("content_hash_mismatch", at),
        }
        recorded_hash
    }

    /// The body's vocabulary, and each kept original file by size and SHA-256.
    fn body(&mut self, meta: &Value, dir: &Path, rel: &[String], at: &str) {
        let body = get(meta, "body");
        self.in_list(get(body, "source"), BODY_SOURCES, at);
        self.list_in(get(body, "preprocessing"), PREPROCESSING, false, at);
        if !get(body, "rtf_kind").is_null() {
            self.in_list(get(body, "rtf_kind"), RTF_KINDS, at);
        }
        for loss in get(body, "loss")
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default()
        {
            self.in_list(get(loss, "reason"), LOSS_REASONS, at);
        }
        let originals = get(body, "originals")
            .as_array()
            .cloned()
            .unwrap_or_default();
        let mut recorded: BTreeSet<String> = BTreeSet::new();
        for original in &originals {
            let file = as_str(get(original, "file")).filter(|f| ORIGINAL_FILES.contains(f));
            let Some(file) = file else {
                self.flag("value_outside_vocabulary", at);
                continue;
            };
            if !get(original, "note").is_null() {
                self.in_list(get(original, "note"), ORIGINAL_NOTES, at);
            }
            recorded.insert(file.to_string());
            let mut file_rel = rel.to_vec();
            file_rel.push(file.to_string());
            self.report.body_files_checked += 1;
            self.check_file(
                &dir.join(file),
                file_rel,
                get(original, "bytes").as_u64(),
                as_str(get(original, "sha256")),
                at,
            );
        }
        for name in ORIGINAL_FILES {
            if !recorded.contains(*name) && dir.join(name).exists() {
                self.flag("file_not_recorded", at);
            }
        }
    }

    /// A recorded file by size and SHA-256; it enters the tree hash.
    fn check_file(
        &mut self,
        path: &Path,
        rel: Vec<String>,
        bytes: Option<u64>,
        sha256: Option<&str>,
        at: &str,
    ) {
        match self.hash_into_manifest(path, rel) {
            None => self.flag("file_missing", at),
            Some((digest, size)) => {
                if bytes != Some(size) {
                    self.flag("file_size_mismatch", at);
                } else if sha256 != Some(hex(digest).as_str()) {
                    self.flag("file_hash_mismatch", at);
                }
            }
        }
    }

    /// Every attachment record, the files and embedded messages it names, and what lies in
    /// `attachments/` that no record names. Returns, per record, the embedded message's own
    /// `content_sha256`.
    fn attachments(
        &mut self,
        meta: &Value,
        dir: &Path,
        rel: &[String],
        at: &str,
    ) -> Vec<Option<String>> {
        let records = get(meta, "attachments")
            .as_array()
            .cloned()
            .unwrap_or_default();
        let attach_dir = dir.join(ATTACHMENTS_DIR);
        let mut attach_rel = rel.to_vec();
        attach_rel.push(ATTACHMENTS_DIR.to_string());
        let mut named: BTreeSet<String> = BTreeSet::new();
        let mut capped_records = 0usize;
        let mut hashes = Vec::with_capacity(records.len());
        for (index, record) in records.iter().enumerate() {
            let rec_at = format!("{at}.a{index}");
            let mut nested_hash = None;
            let method = get(record, "method");
            self.in_list(method, METHODS, &rec_at);
            self.list_in(
                get(get(record, "name"), "adjustments"),
                ADJUSTMENTS,
                false,
                &rec_at,
            );
            let status = as_str(get(record, "status")).filter(|s| ATTACHMENT_STATUSES.contains(s));
            let reason = as_str(get(record, "reason"));
            let is_embedded = as_str(method) == Some(METHOD_EMBEDDED_MESSAGE);
            if status.is_none() {
                self.flag("value_outside_vocabulary", &rec_at);
            }
            if !get(record, "reason").is_null() {
                self.in_list(get(record, "reason"), ATTACHMENT_REASONS, &rec_at);
            }
            let slot = match status {
                Some(ATTACHMENT_EXTRACTED) => Some(0),
                Some(ATTACHMENT_NOT_EXTRACTED) => Some(1),
                Some(ATTACHMENT_FAILED) => Some(2),
                _ => None,
            };
            if let Some(slot) = slot {
                self.report.records_by_status[slot] += 1;
            }
            if let Some(reason) = reason {
                let key = if ATTACHMENT_REASONS.contains(&reason) {
                    reason.to_string()
                } else {
                    "unrecognized".to_string()
                };
                *self.report.reasons.entry(key).or_default() += 1;
            }
            match status {
                Some(ATTACHMENT_EXTRACTED) => {
                    let file = as_str(get(record, "file"));
                    if !get(record, "reason").is_null() {
                        self.flag("status_inconsistent", &rec_at);
                    }
                    match file.filter(|f| is_plain_name(f)) {
                        None => self.flag("status_inconsistent", &rec_at),
                        Some(file) => {
                            named.insert(file.to_string());
                            let mut file_rel = attach_rel.clone();
                            file_rel.push(file.to_string());
                            if is_embedded {
                                if !get(record, "bytes").is_null()
                                    || !get(record, "sha256").is_null()
                                {
                                    self.flag("status_inconsistent", &rec_at);
                                }
                                self.report.derived.embedded_messages_extracted += 1;
                                let nested_dir = attach_dir.join(file);
                                if nested_dir.is_dir() {
                                    nested_hash =
                                        self.message(&nested_dir, &file_rel, &rec_at, true);
                                } else {
                                    self.flag("listed_entry_missing", &rec_at);
                                }
                            } else {
                                self.report.derived.attachments_extracted += 1;
                                self.report.attachment_files_checked += 1;
                                let size = get(record, "bytes").as_u64();
                                self.report.attachment_bytes_checked += size.unwrap_or(0);
                                self.check_file(
                                    &attach_dir.join(file),
                                    file_rel,
                                    size,
                                    as_str(get(record, "sha256")),
                                    &rec_at,
                                );
                            }
                        }
                    }
                }
                Some(_) => {
                    if reason.is_none()
                        || !get(record, "file").is_null()
                        || !get(record, "bytes").is_null()
                        || !get(record, "sha256").is_null()
                    {
                        self.flag("status_inconsistent", &rec_at);
                    }
                    match reason {
                        Some(REASON_DEPTH_CAPPED) => {
                            capped_records += 1;
                            self.report.derived.embedded_messages_not_extracted += 1;
                        }
                        Some(ATTACHMENT_REASON_EMBEDDED_UNREADABLE) => {
                            self.report.derived.embedded_messages_not_extracted += 1;
                        }
                        _ => self.report.derived.attachment_files_not_written += 1,
                    }
                }
                None => {}
            }
            hashes.push(nested_hash);
        }

        // Entries of `attachments/` that no record names: the written record of a message past
        // the depth cap (one for each record with that reason), or a stray file.
        let mut unnamed_capped = 0usize;
        if let Ok(entries) = std::fs::read_dir(&attach_dir) {
            let mut names: Vec<String> = entries
                .filter_map(|e| e.ok())
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect();
            names.sort();
            for name in names {
                if named.contains(&name) {
                    continue;
                }
                let path = attach_dir.join(&name);
                if path.join(METADATA_JSON).is_file() && unnamed_capped < capped_records {
                    unnamed_capped += 1;
                    let mut capped_rel = attach_rel.clone();
                    capped_rel.push(name);
                    self.message(&path, &capped_rel, at, true);
                } else {
                    self.flag("file_not_recorded", at);
                }
            }
        }
        if unnamed_capped < capped_records {
            self.flag("listed_entry_missing", at);
        }
        hashes
    }

    fn compare_counts(&mut self) {
        if !self.report.recorded.present {
            self.flag("counts_mismatch", "root");
            return;
        }
        let d = self.report.derived.clone();
        let pairs: [(&'static str, usize); 7] = [
            ("folders", d.folders),
            ("messages", d.messages),
            ("messages_failed", d.messages_failed),
            ("attachments_extracted", d.attachments_extracted),
            (
                "attachment_files_not_written",
                d.attachment_files_not_written,
            ),
            ("embedded_messages_extracted", d.embedded_messages_extracted),
            (
                "embedded_messages_not_extracted",
                d.embedded_messages_not_extracted,
            ),
        ];
        for (field, found) in pairs {
            let recorded = self.report.recorded.values.get(field).copied().flatten();
            if recorded != Some(found as u64) {
                self.report.count_mismatches.push((field, recorded, found));
                self.flag("counts_mismatch", "root");
            }
        }
    }

    fn tree_hash(&mut self) -> String {
        self.manifest.sort_by(|a, b| a.0.cmp(&b.0));
        let mut hasher = Sha256::new();
        for (rel, digest) in &self.manifest {
            hasher.update(rel.join("/").as_bytes());
            hasher.update([0u8]);
            hasher.update(hex(digest).as_bytes());
            hasher.update(b"\n");
        }
        hex(hasher.finalize())
    }
}

/// Verifies the archive in `dir` (the directory that holds the root `folder.json`) and returns
/// the report. An error means the verifier could not run: `dir` is not an archive root.
pub(crate) fn verify_archive(dir: &Path) -> Result<Report> {
    if !dir.is_dir() {
        bail!("the input is not a directory");
    }
    if !dir.join(FOLDER_JSON).is_file() {
        bail!("the directory has no root folder.json, so it is not an archive");
    }
    let mut verifier = Verifier {
        report: Report::default(),
        manifest: Vec::new(),
    };
    // The schema version is checked first so that an unsupported archive is reported as such.
    let root = std::fs::read(dir.join(FOLDER_JSON))
        .ok()
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok());
    if let Some(root) = &root {
        verifier.report.schema_version = as_str(get(root, "schema_version")).map(printable_token);
        if get(root, "kind").as_str() != Some(KIND_ARCHIVE_ROOT) {
            bail!("the folder.json is not an archive root");
        }
    }
    verifier.folder(dir, &[], "", true);
    verifier.compare_counts();
    // `tsp` stages next to the archive directory; a left-over staging directory is a failed run.
    if let Some(parent) = dir
        .canonicalize()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        && parent.join(STAGING_DIR).exists()
    {
        verifier.flag("staging_left_over", "root");
    }
    verifier.report.tree_sha256 = verifier.tree_hash();
    Ok(verifier.report)
}

/// `--verify-archive`: prints the report; `Ok(true)` when there is no violation.
pub(crate) fn run_archive_verify(dir: &Path) -> Result<bool> {
    let report = verify_archive(dir).context("the archive could not be verified")?;
    for line in report.lines() {
        println!("{line}");
    }
    Ok(report.violation_total() == 0)
}

#[cfg(test)]
mod tests {
    use std::io::Write;
    use std::path::PathBuf;

    use serde_json::json;

    use super::*;
    use crate::export::{ExportOptions, ExportStatus, Preflight, run_export};

    // ---- the content hash --------------------------------------------------

    /// The value `tools/check_content_hash_study.py --test-vector` prints (schema, section 9).
    const VECTOR: &str = "c0cc821745850dbbfca307a22631a7d1f6504b9928b181ccd53c51071a379c31";

    fn vector_meta() -> Value {
        json!({
            "subject": "Quote \" backslash \\ unit\u{1f} del\u{7f} line\u{2028}sep \u{1F600} caf\u{e9}",
            "internet_message_id": "<id@example.com>",
            "body": {
                "internet_codepage": 65001,
                "originals": [
                    {"file": "body.html", "bytes": 3, "sha256": "ab".repeat(32), "note": "as_stored"},
                    {"file": "body.html", "bytes": 9, "sha256": "cd".repeat(32),
                     "note": "recovered_from_rtf_charset_declaration_stale"},
                    {"file": "body.txt", "bytes": 2, "sha256": "ef".repeat(32), "note": null}
                ]
            },
            "envelope": {
                "sender": {"display_name": "A", "address_type": "SMTP",
                           "email_address": "a@example.com", "smtp_address": "a@example.com"},
                "sent_representing": null,
                "recipients": [{"kind": "to", "display_name": null, "address_type": "EX",
                                "email_address": "/O=EX/CN=B", "smtp_address": null}],
                "recipients_unlisted": 0,
                "submit_time_filetime": 133_000_000_000_000_000_i64,
                "delivery_time_filetime": null,
                "date_utc": "ignored",
                "importance": 1,
                "sensitivity": null,
                "conversation_topic": "t",
                "conversation_index_hex": "01abcd",
                "transport_headers": "Received: x\r\nSubject: y"
            },
            "attachments": [
                {"name": {"original": "a.pdf", "adjustments": []}, "method_code": 1,
                 "content_id": null, "status": "extracted", "bytes": 5,
                 "sha256": "01".repeat(32), "file": "ignored", "inline": false, "reason": null},
                {"name": {"original": "", "adjustments": []}, "method_code": 6,
                 "content_id": null, "status": "not_extracted", "bytes": null,
                 "sha256": null, "file": null, "inline": false, "reason": "ole_object"}
            ]
        })
    }

    #[test]
    fn the_recomputed_hash_reproduces_the_schema_test_vector() {
        assert_eq!(
            recompute_content_sha256(&vector_meta(), &[None, None]).as_deref(),
            Some(VECTOR)
        );
    }

    #[test]
    fn an_embedded_messages_hash_changes_its_parents() {
        let with = recompute_content_sha256(&vector_meta(), &[Some("02".repeat(32)), None]);
        assert_ne!(with.as_deref(), Some(VECTOR));
    }

    #[test]
    fn a_message_that_was_not_read_has_no_hash() {
        let mut meta = vector_meta();
        meta["body"] = Value::Null;
        assert_eq!(recompute_content_sha256(&meta, &[]), None);
    }

    // ---- the vocabulary ------------------------------------------------------

    #[test]
    fn the_violation_classes_are_documented_and_unique() {
        let doc = include_str!("../docs/cli.md");
        let unique: BTreeSet<&str> = VIOLATION_CLASSES.iter().copied().collect();
        assert_eq!(unique.len(), VIOLATION_CLASSES.len());
        for class in VIOLATION_CLASSES {
            assert!(
                doc.contains(&format!("`{class}`")),
                "the violation class `{class}` is not in docs/cli.md"
            );
        }
    }

    // ---- synthetic archives ---------------------------------------------------

    const TICKS: u64 = 133_000_000_000_000_000;

    fn entry(ty: u16, id: u16, value: [u8; 8]) -> Vec<u8> {
        let mut v = Vec::new();
        v.extend_from_slice(&ty.to_le_bytes());
        v.extend_from_slice(&id.to_le_bytes());
        v.extend_from_slice(&6u32.to_le_bytes());
        v.extend_from_slice(&value);
        v
    }

    fn utf16(s: &str) -> Vec<u8> {
        s.encode_utf16().flat_map(|u| u.to_le_bytes()).collect()
    }

    fn put(comp: &mut cfb::CompoundFile<std::fs::File>, path: &str, bytes: &[u8]) {
        let mut stream = comp.create_stream(path).expect("create stream");
        stream.write_all(bytes).expect("write stream");
        stream.flush().expect("flush stream");
    }

    struct Att<'a> {
        method: i32,
        name: Option<&'a str>,
        data: Option<&'a [u8]>,
        embedded: Option<Msg<'a>>,
    }

    struct Msg<'a> {
        subject: &'a str,
        html: Option<&'a [u8]>,
        attachments: Vec<Att<'a>>,
    }

    fn file<'a>(name: &'a str, data: &'a [u8]) -> Att<'a> {
        Att {
            method: 1,
            name: Some(name),
            data: Some(data),
            embedded: None,
        }
    }

    fn write_streams(
        comp: &mut cfb::CompoundFile<std::fs::File>,
        base: &str,
        m: &Msg<'_>,
        header_len: usize,
    ) {
        let mut props = vec![0u8; header_len];
        props.extend(entry(0x0040, 0x0E06, TICKS.to_le_bytes()));
        put(comp, &format!("{base}/__properties_version1.0"), &props);
        put(
            comp,
            &format!("{base}/__substg1.0_0037001F"),
            &utf16(m.subject),
        );
        put(
            comp,
            &format!("{base}/__substg1.0_1000001F"),
            &utf16("text"),
        );
        if let Some(html) = m.html {
            put(comp, &format!("{base}/__substg1.0_10130102"), html);
        }
        for (i, a) in m.attachments.iter().enumerate() {
            let storage = format!("{base}/__attach_version1.0_#{i:08X}");
            comp.create_storage(&storage).expect("attachment storage");
            let mut props = vec![0u8; 8];
            let mut method = [0u8; 8];
            method[..4].copy_from_slice(&a.method.to_le_bytes());
            props.extend(entry(0x0003, 0x3705, method));
            put(comp, &format!("{storage}/__properties_version1.0"), &props);
            if let Some(name) = a.name {
                put(
                    comp,
                    &format!("{storage}/__substg1.0_3707001F"),
                    &utf16(name),
                );
            }
            if let Some(data) = a.data {
                put(comp, &format!("{storage}/__substg1.0_37010102"), data);
            }
            if let Some(inner) = &a.embedded {
                let inner_base = format!("{storage}/__substg1.0_3701000D");
                comp.create_storage(&inner_base).expect("embedded storage");
                write_streams(comp, &inner_base, inner, 24);
            }
        }
    }

    fn write_msg(path: &Path, m: &Msg<'_>) {
        let mut comp = cfb::create(path).expect("create CFB");
        write_streams(&mut comp, "", m, 32);
    }

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("tsp-vfy-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    fn never_asked(_: &Preflight) -> bool {
        panic!("the user must not be asked in this case");
    }

    /// Exports a directory with two messages (one plain, one with an HTML body, a by-value file,
    /// an OLE object, an attachment without data, and an embedded message holding a file) and
    /// returns the work directory and the archive directory.
    fn exported(tag: &str) -> (PathBuf, PathBuf) {
        let dir = temp_dir(tag);
        let src = dir.join("mail");
        std::fs::create_dir_all(src.join("Sub")).unwrap();
        write_msg(
            &src.join("a.msg"),
            &Msg {
                subject: "Plain",
                html: None,
                attachments: vec![],
            },
        );
        write_msg(
            &src.join("Sub").join("b.msg"),
            &Msg {
                subject: "Rich",
                html: Some(b"<html><body><p>Hello</p></body></html>"),
                attachments: vec![
                    file("ok.bin", b"fine bytes"),
                    Att {
                        method: 6,
                        name: Some("obj.bin"),
                        data: None,
                        embedded: None,
                    },
                    Att {
                        method: 1,
                        name: Some("gone.bin"),
                        data: None,
                        embedded: None,
                    },
                    Att {
                        method: 5,
                        name: None,
                        data: None,
                        embedded: Some(Msg {
                            subject: "Inner",
                            html: None,
                            attachments: vec![file("inner.bin", b"inner bytes")],
                        }),
                    },
                ],
            },
        );
        let out = dir.join("out");
        let options = ExportOptions {
            overwrite: false,
            source_hash: true,
            interactive: false,
            fail_on_loss: false,
        };
        let status = run_export(&src, &out, &options, &mut never_asked).expect("export runs");
        assert_eq!(status, ExportStatus::Completed);
        (dir, out.join("mail"))
    }

    /// The shallowest entry called `name` under `dir`: the direct children are looked at first, then each
    /// subdirectory in name order, so the answer does not depend on the order the file system lists
    /// entries in (NTFS lists `attachments` before `metadata.json`; ext4 does not).
    fn find(dir: &Path, name: &str) -> PathBuf {
        let direct = dir.join(name);
        if direct.exists() {
            return direct;
        }
        let mut subdirs: Vec<PathBuf> = std::fs::read_dir(dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .collect();
        subdirs.sort();
        for sub in subdirs {
            let found = find(&sub, name);
            if found.exists() {
                return found;
            }
        }
        PathBuf::from("/nonexistent/none")
    }

    fn classes(report: &Report) -> Vec<&'static str> {
        report.violations.keys().copied().collect()
    }

    #[test]
    fn a_fresh_export_verifies_clean_and_the_counts_agree() {
        let (dir, archive) = exported("clean");
        let report = verify_archive(&archive).expect("verifies");
        assert_eq!(report.violation_total(), 0, "{:?}", report.lines());
        assert_eq!(report.messages, 2);
        assert_eq!(report.messages_complete + report.messages_partial, 2);
        assert_eq!(report.embedded_found, 1);
        assert_eq!(report.folders, 1);
        // ok.bin, inner.bin extracted; obj.bin and gone.bin not.
        assert_eq!(report.records_by_status, [3, 1, 1]);
        assert_eq!(report.attachment_files_checked, 2);
        assert_eq!(report.derived.attachments_extracted, 2);
        assert_eq!(report.derived.attachment_files_not_written, 2);
        assert_eq!(report.derived.embedded_messages_extracted, 1);
        assert!(report.count_mismatches.is_empty());
        assert_eq!(report.export_state.as_deref(), Some("finished"));
        assert_eq!(report.source_kind.as_deref(), Some("msg_directory"));
        assert_eq!(report.tree_sha256.len(), 64);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_tree_hash_is_the_documented_formula_over_the_files_on_disk() {
        let (dir, archive) = exported("treehash");
        let mut files: Vec<(Vec<String>, Vec<u8>)> = Vec::new();
        fn walk(dir: &Path, rel: &mut Vec<String>, into: &mut Vec<(Vec<String>, Vec<u8>)>) {
            for entry in std::fs::read_dir(dir).unwrap().filter_map(|e| e.ok()) {
                rel.push(entry.file_name().to_string_lossy().into_owned());
                if entry.path().is_dir() {
                    walk(&entry.path(), rel, into);
                } else {
                    into.push((rel.clone(), std::fs::read(entry.path()).unwrap()));
                }
                rel.pop();
            }
        }
        walk(&archive, &mut Vec::new(), &mut files);
        files.sort_by(|a, b| a.0.cmp(&b.0));
        let mut hasher = Sha256::new();
        for (rel, bytes) in &files {
            hasher.update(rel.join("/").as_bytes());
            hasher.update([0u8]);
            hasher.update(hex(Sha256::digest(bytes)).as_bytes());
            hasher.update(b"\n");
        }
        let expected = hex(hasher.finalize());
        let report = verify_archive(&archive).expect("verifies");
        assert_eq!(report.tree_sha256, expected);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn verifying_twice_gives_the_same_report_and_changes_nothing() {
        let (dir, archive) = exported("twice");
        let first = verify_archive(&archive).expect("verifies");
        let second = verify_archive(&archive).expect("verifies");
        assert_eq!(first.lines(), second.lines());
        assert_eq!(first.tree_sha256, second.tree_sha256);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_deleted_attachment_file_is_file_missing() {
        let (dir, archive) = exported("deleted");
        std::fs::remove_file(find(&archive, "ok.bin")).unwrap();
        let report = verify_archive(&archive).expect("verifies");
        assert_eq!(classes(&report), vec!["file_missing"]);
        assert_eq!(report.violation_total(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_changed_byte_is_a_hash_mismatch_and_a_changed_length_a_size_mismatch() {
        let (dir, archive) = exported("changed");
        std::fs::write(find(&archive, "ok.bin"), b"fine byteX").unwrap();
        let report = verify_archive(&archive).expect("verifies");
        assert_eq!(classes(&report), vec!["file_hash_mismatch"]);
        std::fs::write(find(&archive, "ok.bin"), b"short").unwrap();
        let report = verify_archive(&archive).expect("verifies");
        assert_eq!(classes(&report), vec!["file_size_mismatch"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_message_directory_missing_from_its_folder_json_is_entry_not_listed() {
        let (dir, archive) = exported("unlisted");
        let folder_json = archive.join("folder.json");
        let mut root: Value =
            serde_json::from_slice(&std::fs::read(&folder_json).unwrap()).unwrap();
        let children = root["children"].as_array_mut().unwrap();
        let before = children.len();
        children.retain(|c| c["kind"] != "message");
        assert!(
            children.len() < before,
            "the test archive has a message at the top"
        );
        std::fs::write(&folder_json, serde_json::to_vec(&root).unwrap()).unwrap();
        let report = verify_archive(&archive).expect("verifies");
        assert!(classes(&report).contains(&"entry_not_listed"));
        assert!(classes(&report).contains(&"counts_mismatch"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_listed_child_without_a_directory_is_listed_entry_missing() {
        let (dir, archive) = exported("listedgone");
        std::fs::remove_dir_all(archive.join("Sub")).unwrap();
        let report = verify_archive(&archive).expect("verifies");
        assert!(classes(&report).contains(&"listed_entry_missing"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_wrong_status_or_value_is_reported() {
        let (dir, archive) = exported("status");
        let path = find(&archive, "metadata.json");
        // Find the message with attachments (the "Rich" one).
        let rich = find(&archive.join("Sub"), "metadata.json");
        let _ = path;
        let mut meta: Value = serde_json::from_slice(&std::fs::read(&rich).unwrap()).unwrap();
        meta["status"] = json!("complete");
        std::fs::write(&rich, serde_json::to_vec(&meta).unwrap()).unwrap();
        let report = verify_archive(&archive).expect("verifies");
        assert!(classes(&report).contains(&"status_inconsistent"));
        meta["status"] = json!("flawless");
        std::fs::write(&rich, serde_json::to_vec(&meta).unwrap()).unwrap();
        let report = verify_archive(&archive).expect("verifies");
        assert!(classes(&report).contains(&"value_outside_vocabulary"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_changed_recorded_field_breaks_the_content_hash() {
        let (dir, archive) = exported("contenthash");
        let rich = find(&archive.join("Sub"), "metadata.json");
        let mut meta: Value = serde_json::from_slice(&std::fs::read(&rich).unwrap()).unwrap();
        meta["subject"] = json!("Something else");
        std::fs::write(&rich, serde_json::to_vec(&meta).unwrap()).unwrap();
        let report = verify_archive(&archive).expect("verifies");
        assert_eq!(classes(&report), vec!["content_hash_mismatch"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_wrong_attachment_count_field_is_reported() {
        let (dir, archive) = exported("countfield");
        let rich = find(&archive.join("Sub"), "metadata.json");
        let mut meta: Value = serde_json::from_slice(&std::fs::read(&rich).unwrap()).unwrap();
        meta["attachments_not_extracted"] = json!(0);
        std::fs::write(&rich, serde_json::to_vec(&meta).unwrap()).unwrap();
        let report = verify_archive(&archive).expect("verifies");
        assert!(classes(&report).contains(&"attachment_count_field_mismatch"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_wrong_root_count_is_a_counts_mismatch_with_the_field_named() {
        let (dir, archive) = exported("rootcount");
        let folder_json = archive.join("folder.json");
        let mut root: Value =
            serde_json::from_slice(&std::fs::read(&folder_json).unwrap()).unwrap();
        root["root"]["counts"]["messages"] = json!(99);
        std::fs::write(&folder_json, serde_json::to_vec(&root).unwrap()).unwrap();
        let report = verify_archive(&archive).expect("verifies");
        assert_eq!(classes(&report), vec!["counts_mismatch"]);
        assert_eq!(report.count_mismatches, vec![("messages", Some(99), 2)]);
        assert!(
            report
                .lines()
                .iter()
                .any(|l| l == "verify_archive_count_mismatch field=messages recorded=99 found=2")
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_unfinished_export_and_a_leftover_staging_directory_are_reported() {
        let (dir, archive) = exported("unfinished");
        let folder_json = archive.join("folder.json");
        let mut root: Value =
            serde_json::from_slice(&std::fs::read(&folder_json).unwrap()).unwrap();
        root["root"]["export_state"] = json!("in_progress");
        std::fs::write(&folder_json, serde_json::to_vec(&root).unwrap()).unwrap();
        std::fs::create_dir_all(dir.join("out").join(STAGING_DIR)).unwrap();
        let report = verify_archive(&archive).expect("verifies");
        let found = classes(&report);
        assert!(found.contains(&"export_state_not_finished"));
        assert!(found.contains(&"staging_left_over"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_file_nobody_recorded_is_counted_and_a_user_file_is_not_a_violation() {
        let (dir, archive) = exported("foreign");
        std::fs::write(archive.join("notes.txt"), b"mine").unwrap();
        let report = verify_archive(&archive).expect("verifies");
        assert_eq!(report.violation_total(), 0);
        assert_eq!(report.foreign_files, 1);
        // A stray file inside `attachments/` is not a user file: no record names it.
        std::fs::write(find(&archive, "attachments").join("stray.bin"), b"x").unwrap();
        let report = verify_archive(&archive).expect("verifies");
        assert_eq!(classes(&report), vec!["file_not_recorded"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// `names[0]` holding `names[1]` as an embedded message, and so on down the list.
    fn chain<'a>(names: &[&'a str]) -> Msg<'a> {
        let attachments = if names.len() > 1 {
            vec![Att {
                method: 5,
                name: None,
                data: None,
                embedded: Some(chain(&names[1..])),
            }]
        } else {
            vec![file("leaf.bin", b"leaf")]
        };
        Msg {
            subject: names[0],
            html: None,
            attachments,
        }
    }

    #[test]
    fn a_message_past_the_depth_cap_verifies_and_its_counts_are_re_derived() {
        let dir = temp_dir("capped");
        let src = dir.join("c.msg");
        write_msg(&src, &chain(&["Outer", "L1", "L2", "L3", "L4"]));
        let out = dir.join("out");
        let options = ExportOptions {
            overwrite: false,
            source_hash: true,
            interactive: false,
            fail_on_loss: false,
        };
        run_export(&src, &out, &options, &mut never_asked).expect("export runs");
        let report = verify_archive(&out.join("c")).expect("verifies");
        assert_eq!(report.violation_total(), 0, "{:?}", report.lines());
        // L1 to L3 are written in full, L4 only as a record: one embedded message not extracted.
        assert_eq!(report.embedded_found, 4);
        assert_eq!(report.derived.embedded_messages_extracted, 3);
        assert_eq!(report.derived.embedded_messages_not_extracted, 1);
        assert!(
            report.count_mismatches.is_empty(),
            "{:?}",
            report.count_mismatches
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The regression gate on real data, in the `TSP_FIXTURE_DIR` pattern of `src/tests.rs`: the
    /// `.msg` corpus is exported to a scratch directory and the archive must verify clean.
    /// Skipped, with a note, when the variable is not set.
    #[test]
    fn fixture_corpus_export_verifies_clean() {
        let Some(fixtures) = std::env::var_os("TSP_FIXTURE_DIR") else {
            eprintln!("TSP_FIXTURE_DIR not set; skipping the archive verifier corpus gate");
            return;
        };
        let fixtures = PathBuf::from(fixtures);
        let dir = temp_dir("corpus");
        let out = dir.join("out");
        let options = ExportOptions {
            overwrite: false,
            source_hash: true,
            interactive: false,
            fail_on_loss: false,
        };
        run_export(&fixtures, &out, &options, &mut never_asked).expect("export runs");
        let stem = fixtures
            .canonicalize()
            .ok()
            .and_then(|p| p.file_name().map(|n| n.to_os_string()))
            .expect("the corpus directory has a name");
        let report = verify_archive(&out.join(stem)).expect("verifies");
        assert_eq!(report.violation_total(), 0, "{:?}", report.lines());
        assert!(report.messages > 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_directory_that_is_not_an_archive_is_an_error_not_a_report() {
        let dir = temp_dir("notarchive");
        assert!(verify_archive(&dir).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_report_prints_no_name_or_path_from_the_archive() {
        let (dir, archive) = exported("privacy");
        let text = verify_archive(&archive).unwrap().lines().join("\n");
        for word in ["Plain", "Rich", "Inner", "ok.bin", "obj.bin", "mail", "Sub"] {
            assert!(!text.contains(word), "the report contains `{word}`");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
