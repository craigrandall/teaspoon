//! Pure rendering of the archive files (M4c): `message.md`, `metadata.json`, and `folder.json`,
//! and since M4e-2b the body: what is selected and converted, the original body files that are
//! kept, and the `body` object in `metadata.json`. Since M4f, `metadata.json` also records every
//! attachment (extracted or not, with size and SHA-256 when extracted).
//!
//! No I/O. Output is deterministic: struct fields serialize in declaration order, there are no
//! maps, no absolute paths, and no export-time values, so two exports of the same source file
//! (same name and bytes) at output roots of the same length are byte-identical: the root records
//! the source's name, size and SHA-256, and names near the path budget depend on the root's
//! length. `schema_version` is `1.0`; `docs/schema/archive-schema-1.md` is the normative
//! text, and a change of field or meaning follows its version rule (section 2).

use std::collections::BTreeSet;

use anyhow::{Context, Result};
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::body::{
    BodySource, ConversionFailed, Rendered, Selection, attachment_link, content_id_key,
    convert_html_isolated, count_cid_references, failed_selection, find_cid_references,
    render_with, replace_ranges, select_body,
};
use crate::content_hash::content_sha256;
use crate::layout;
use crate::model::{Address, BodyForms, Envelope, MessageContent, RecipientKind};
use crate::naming::NameFlag;
use crate::shared::{
    ATTACH_METHOD_BY_REFERENCE, ATTACH_METHOD_BY_REFERENCE_ONLY,
    ATTACH_METHOD_BY_REFERENCE_RESOLVE, ATTACH_METHOD_BY_VALUE, ATTACH_METHOD_EMBEDDED_MESSAGE,
    ATTACH_METHOD_NONE, ATTACH_METHOD_OLE, run_contained,
};
use crate::vocab::{
    ATTACHMENT_EXTRACTED, KIND_ARCHIVE_ROOT, KIND_EMBEDDED_MESSAGE, KIND_FOLDER, KIND_MESSAGE,
    METHOD_BY_REFERENCE, METHOD_BY_REFERENCE_ONLY, METHOD_BY_REFERENCE_RESOLVE, METHOD_BY_VALUE,
    METHOD_EMBEDDED_MESSAGE, METHOD_NONE, METHOD_OLE, METHOD_UNREADABLE, METHOD_UNRECOGNIZED,
    NOTE_AS_STORED, NOTE_RECOVERED_FROM_RTF, REASON_ATTACHMENTS_NOT_EXTRACTED,
    REASON_BODY_FORM_UNREADABLE, REASON_DEPTH_CAPPED, REASON_FORMATTED_BODIES_NOT_CONVERTED,
    REASON_MESSAGE_UNREADABLE, REASON_RECIPIENTS_INCOMPLETE, RECIPIENT_BCC, RECIPIENT_CC,
    RECIPIENT_TO, SCOPE_ITEMS_NOT_EXPORTED_PST, SCOPE_PROPERTIES_NOT_PRESERVED, SOURCE_PST_FILE,
    STATUS_COMPLETE, STATUS_FAILED, STATUS_PARTIAL,
};
pub(crate) use crate::vocab::{BODY_HTML_NAME, BODY_RTF_NAME, BODY_TXT_NAME};

pub(crate) const SCHEMA_VERSION: &str = "1.0";
/// The major of `SCHEMA_VERSION`: the newest this build may replace.
pub(crate) const SCHEMA_MAJOR: u64 = 1;
/// What releases through `v0.1.47` wrote. `tsp` still counts such an archive as its own.
pub(crate) const SCHEMA_DRAFT: &str = "0.1-draft";
pub(crate) const TOOL_NAME: &str = "teaspoon";
pub(crate) const FOLDER_JSON_NAME: &str = layout::FOLDER_JSON;
pub(crate) const MESSAGE_MD_NAME: &str = layout::MESSAGE_MD;
pub(crate) const METADATA_JSON_NAME: &str = layout::METADATA_JSON;
const UNTITLED: &str = "(no subject)";

/// The converter recorded in the `body` object. Pinned `=0.5.4` in `Cargo.toml`; a change of the
/// pin must change this too (the converter ADR's revisit condition).
pub(crate) const CONVERTER_NAME: &str = "htmd";
pub(crate) const CONVERTER_VERSION: &str = "0.5.4";

/// How a directory name was derived from the source name.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct NameRecord {
    /// The source name before any change (a subject or a folder name; may be empty).
    pub(crate) original: String,
    /// What the naming rules did to it, as stable snake_case labels.
    pub(crate) adjustments: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct ConverterRecord {
    pub(crate) name: &'static str,
    pub(crate) version: &'static str,
}

/// One kept original body file.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct OriginalRecord {
    pub(crate) file: &'static str,
    pub(crate) bytes: u64,
    /// SHA-256 of the file's bytes as lower-case hex.
    pub(crate) sha256: String,
    /// `as_stored` (native HTML bytes), `recovered_from_rtf_charset_declaration_stale` (HTML
    /// recovered from the RTF, UTF-8, whose `charset=` declaration is stale), or null.
    pub(crate) note: Option<&'static str>,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct CidRecord {
    pub(crate) total: u64,
    pub(crate) distinct: u64,
    /// References rewritten in `message.md` to the extracted attachment (M4f-2b).
    pub(crate) rewritten: u64,
    /// References left as written because no attachment of the message has that content ID.
    pub(crate) unresolved_no_attachment: u64,
    /// References left as written because the attachment(s) with that content ID were not
    /// extracted.
    pub(crate) unresolved_not_extracted: u64,
    /// References left as written because more than one extracted attachment has that ID.
    pub(crate) unresolved_ambiguous: u64,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct LossRecord {
    pub(crate) reason: &'static str,
    pub(crate) count: u64,
}

/// The `decoding` object of the `body` object (plan decision 17): the Windows code pages the
/// HTML behind `message.md` was decoded under, and those under which bytes were replaced. Both
/// lists are ascending. `code_pages` holds a page when at least one byte sequence became a
/// non-ASCII character (65001 for UTF-8, which is also what a native HTML body with no stored
/// code page is read as); `replaced_code_pages` holds a page when at least one byte was replaced
/// by U+FFFD, including a page with no decoder.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct DecodingRecord {
    pub(crate) code_pages: Vec<u32>,
    pub(crate) replaced_code_pages: Vec<u32>,
}

/// The `body` object (draft schema; body ADR, decision 4). Field order is the serialization
/// order.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct BodyRecord {
    /// `native_html`, `rtf_html`, `plain_text`, or `none`: the source actually used.
    pub(crate) source: &'static str,
    /// Set when the Markdown in `message.md` came from a conversion.
    pub(crate) converter: Option<ConverterRecord>,
    /// Preprocessing steps that changed something, from the closed list.
    pub(crate) preprocessing: Vec<&'static str>,
    /// `PidTagInternetCodepage` as stored, when the message has one.
    pub(crate) internet_codepage: Option<u32>,
    /// The code pages the converted HTML was decoded under; `null` when no HTML was converted
    /// (source `plain_text` or `none`).
    pub(crate) decoding: Option<DecodingRecord>,
    /// What the message's RTF is (`encapsulated_html`, `encapsulated_text`, `plain_rtf`, or
    /// `not_rtf`); `null` when the message has no RTF.
    pub(crate) rtf_kind: Option<&'static str>,
    /// Kept original files, in the order `body.html`, `body.rtf`, `body.txt`.
    pub(crate) originals: Vec<OriginalRecord>,
    /// `cid:` link destinations in the converted Markdown: how many, how many distinct, and what
    /// became of them (M4f-2b). `total` is `rewritten` plus the three `unresolved_*` counts.
    pub(crate) cid_references: CidRecord,
    /// Formatting loss, in the vocabulary's order, only reasons with a count above zero.
    pub(crate) loss: Vec<LossRecord>,
    /// The kept files are byte copies of source content and are exempt from the file contract's
    /// UTF-8-without-BOM and LF rules.
    pub(crate) kept_files_exempt_from_file_rules: bool,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct AddressRecord {
    pub(crate) display_name: Option<String>,
    pub(crate) address_type: Option<String>,
    pub(crate) email_address: Option<String>,
    pub(crate) smtp_address: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct RecipientRecord {
    /// `to`, `cc`, or `bcc`.
    pub(crate) kind: &'static str,
    #[serde(flatten)]
    pub(crate) address: AddressRecord,
}

/// The envelope as recorded in `metadata.json` (draft schema). Times are FILETIME ticks as the
/// source stores them, plus one derived UTC string for readers; importance and sensitivity are
/// the stored integers.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct EnvelopeRecord {
    pub(crate) sender: Option<AddressRecord>,
    pub(crate) sent_representing: Option<AddressRecord>,
    pub(crate) recipients: Vec<RecipientRecord>,
    pub(crate) recipients_unlisted: usize,
    pub(crate) submit_time_filetime: Option<i64>,
    pub(crate) delivery_time_filetime: Option<i64>,
    /// The submit time (else the delivery time) as `YYYY-MM-DDTHH:MM:SSZ`, or null when absent
    /// or not representable.
    pub(crate) date_utc: Option<String>,
    pub(crate) importance: Option<i32>,
    pub(crate) sensitivity: Option<i32>,
    pub(crate) conversation_topic: Option<String>,
    /// Lower-case hex of `PidTagConversationIndex`.
    pub(crate) conversation_index_hex: Option<String>,
    pub(crate) transport_headers: Option<String>,
}

/// `PidTagAttachMethod` as a stable label.
pub(crate) fn method_label(method: Option<i32>) -> &'static str {
    match method {
        None => METHOD_UNREADABLE,
        Some(ATTACH_METHOD_NONE) => METHOD_NONE,
        Some(ATTACH_METHOD_BY_VALUE) => METHOD_BY_VALUE,
        Some(ATTACH_METHOD_BY_REFERENCE) => METHOD_BY_REFERENCE,
        Some(ATTACH_METHOD_BY_REFERENCE_RESOLVE) => METHOD_BY_REFERENCE_RESOLVE,
        Some(ATTACH_METHOD_BY_REFERENCE_ONLY) => METHOD_BY_REFERENCE_ONLY,
        Some(ATTACH_METHOD_EMBEDDED_MESSAGE) => METHOD_EMBEDDED_MESSAGE,
        Some(ATTACH_METHOD_OLE) => METHOD_OLE,
        Some(_) => METHOD_UNRECOGNIZED,
    }
}

/// One attachment as recorded in `metadata.json` (draft schema), in storage order. Every
/// attachment has a record whether or not a file was written.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct AttachmentRecord {
    /// The source name before any change, and what the naming rules did to it.
    pub(crate) name: NameRecord,
    /// `by_value`, `by_reference`, `embedded_message`, `ole`, and so on (see [`method_label`]).
    pub(crate) method: &'static str,
    /// `PidTagAttachMethod` as stored, when it could be read.
    pub(crate) method_code: Option<i32>,
    pub(crate) content_id: Option<String>,
    /// The content ID is referenced by a `cid:` link in the converted body (M4f-2b), whether or
    /// not the link could be rewritten.
    pub(crate) inline: bool,
    /// `extracted`, `not_extracted`, or `failed`.
    pub(crate) status: &'static str,
    /// Why an attachment was not extracted or failed; null when extracted.
    pub(crate) reason: Option<&'static str>,
    /// The file name under `attachments/` when extracted.
    pub(crate) file: Option<String>,
    /// Size and SHA-256 (lower-case hex) of what was written, when extracted.
    pub(crate) bytes: Option<u64>,
    pub(crate) sha256: Option<String>,
    /// For an extracted embedded message, the `content_sha256` of its own record. Not written
    /// here: it is part of the parent's hash (schema document, section 9).
    #[serde(skip)]
    pub(crate) message_content_sha256: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct MessageMetadata {
    pub(crate) schema_version: &'static str,
    pub(crate) kind: &'static str,
    /// The `.msg` file this message came from: its name, or its path relative to the input
    /// directory (always `/`-separated). Never an absolute path.
    pub(crate) source_file: String,
    /// Where a PST message sits in its store (omitted for `.msg`): its node ID and the store's
    /// provider UID (draft schema, M4i). Never a name or a path.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) pst_identity: Option<PstIdentity>,
    pub(crate) subject: Option<String>,
    pub(crate) internet_message_id: Option<String>,
    pub(crate) time_filetime: Option<i64>,
    pub(crate) directory: NameRecord,
    /// `null`, like `envelope` and `attachments`, when the message was not read.
    pub(crate) body: Option<BodyRecord>,
    pub(crate) envelope: Option<EnvelopeRecord>,
    /// How many of this message's attachments are not extracted (status other than `extracted`);
    /// for a message at the nesting cap, how many direct attachments it has; `null` when the
    /// message could not be read.
    pub(crate) attachments_not_extracted: Option<usize>,
    /// Every top-level attachment, in storage order.
    pub(crate) attachments: Option<Vec<AttachmentRecord>>,
    /// The strict content hash (`content_hash.rs`); `null` when the message was not read.
    pub(crate) content_sha256: Option<String>,
    pub(crate) status: &'static str,
    pub(crate) status_reasons: Vec<&'static str>,
}

/// The source identifiers of a PST item (identity ADR, points 2 and 3): the node ID, unique
/// within the PST, and the store's provider UID as lower-case hex. A folder also carries its
/// entry ID (4 zero flag bytes, the provider UID, and the node ID little-endian, as lower-case
/// hex). Additive draft fields: omitted for `.msg` input.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct PstIdentity {
    pub(crate) node_id: u32,
    pub(crate) provider_uid: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) entry_id: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct ChildRecord {
    pub(crate) kind: &'static str,
    pub(crate) directory_name: String,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct SourceRecord {
    /// `msg_file` or `msg_directory`.
    pub(crate) kind: &'static str,
    /// The input's own name (file name or directory name), never a path.
    pub(crate) name: String,
    pub(crate) size_bytes: u64,
    /// SHA-256 as lower-case hex; `null` when `--no-source-hash` was given.
    pub(crate) sha256: Option<String>,
    /// What the hash covers: `file`, or `listing_of_exported_msg_files` (the SHA-256 of
    /// lines `<relative path>\t<file SHA-256>\n` in sorted path order).
    pub(crate) sha256_scope: &'static str,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct RootCounts {
    pub(crate) folders: usize,
    pub(crate) messages: usize,
    /// Top-level messages that could not be read (included in `messages`).
    pub(crate) messages_failed: usize,
    /// Attachment files written (by-value attachments extracted).
    pub(crate) attachments_extracted: usize,
    /// Planned attachment files not written: not extracted by design, or failed, or inside an
    /// embedded message that was not written (below the depth cap, or unreadable).
    pub(crate) attachment_files_not_written: usize,
    /// Embedded messages written as nested message folders.
    pub(crate) embedded_messages_extracted: usize,
    pub(crate) embedded_messages_not_extracted: usize,
    /// Associated items the PST walk skipped (hidden rules and the like); `0` for `.msg` input.
    pub(crate) associated_items_skipped: usize,
}

/// What no export keeps or writes, declared once for the whole archive instead of on every
/// message. Both lists are closed (`vocab`).
#[derive(Debug, Clone, Serialize)]
pub(crate) struct ScopeRecord {
    /// Message properties that no export keeps.
    pub(crate) properties_not_preserved: Vec<&'static str>,
    /// Items the source holds that no export writes: for a PST, the associated items and everything
    /// outside the IPM subtree; none for `.msg` input.
    pub(crate) items_not_exported: Vec<&'static str>,
}

impl ScopeRecord {
    /// The scope for a source of this kind (`SourceRecord::kind`).
    pub(crate) fn for_source(source_kind: &str) -> Self {
        Self {
            properties_not_preserved: SCOPE_PROPERTIES_NOT_PRESERVED.to_vec(),
            items_not_exported: if source_kind == SOURCE_PST_FILE {
                SCOPE_ITEMS_NOT_EXPORTED_PST.to_vec()
            } else {
                Vec::new()
            },
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct RootRecord {
    pub(crate) tool: &'static str,
    pub(crate) tool_version: &'static str,
    /// `in_progress` while an export is running (and if it was interrupted), `finished` after.
    pub(crate) export_state: &'static str,
    pub(crate) source: SourceRecord,
    pub(crate) max_path_units_allowed: usize,
    pub(crate) planned_longest_relative_path_units: usize,
    pub(crate) counts: RootCounts,
    pub(crate) scope: ScopeRecord,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct FolderMetadata {
    pub(crate) schema_version: &'static str,
    pub(crate) kind: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) directory: Option<NameRecord>,
    /// Where a PST folder sits in its store (omitted for `.msg` input and for the archive root).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) pst_identity: Option<PstIdentity>,
    pub(crate) children: Vec<ChildRecord>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) root: Option<RootRecord>,
}

impl FolderMetadata {
    pub(crate) fn folder(directory: NameRecord, children: Vec<ChildRecord>) -> Self {
        FolderMetadata {
            schema_version: SCHEMA_VERSION,
            kind: KIND_FOLDER,
            directory: Some(directory),
            pst_identity: None,
            children,
            root: None,
        }
    }

    /// The same folder record carrying its PST identity (`None` leaves it as it was).
    pub(crate) fn with_pst_identity(mut self, identity: Option<PstIdentity>) -> Self {
        self.pst_identity = identity;
        self
    }

    pub(crate) fn archive_root(root: RootRecord, children: Vec<ChildRecord>) -> Self {
        FolderMetadata {
            schema_version: SCHEMA_VERSION,
            kind: KIND_ARCHIVE_ROOT,
            directory: None,
            pst_identity: None,
            children,
            root: Some(root),
        }
    }
}

/// Everything needed to render the root `folder.json` in either status.
#[derive(Debug, Clone)]
pub(crate) struct RootSpec {
    pub(crate) record: RootRecord,
    pub(crate) children: Vec<ChildRecord>,
}

impl RootSpec {
    pub(crate) fn render(&self, export_state: &'static str) -> Result<String> {
        let mut record = self.record.clone();
        record.export_state = export_state;
        to_json(&FolderMetadata::archive_root(record, self.children.clone()))
    }
}

/// Pretty JSON with two-space indentation, LF line endings, and one trailing newline.
pub(crate) fn to_json<T: Serialize>(value: &T) -> Result<String> {
    let mut text = serde_json::to_string_pretty(value).context("failed to serialize JSON")?;
    text.push('\n');
    Ok(text)
}

/// The naming flags as stable labels (`NameFlag::label`), in the flags' own (deterministic) order.
pub(crate) fn adjustment_names(flags: &BTreeSet<NameFlag>) -> Vec<String> {
    flags.iter().map(|f| f.label().to_string()).collect()
}

/// The heading text: the subject with every whitespace run collapsed to one space and control
/// characters removed; `(no subject)` when nothing is left.
pub(crate) fn title_for(subject: Option<&str>) -> String {
    let words: Vec<&str> = subject
        .unwrap_or("")
        .split(char::is_whitespace)
        .filter(|w| !w.is_empty())
        .collect();
    let joined = words.join(" ");
    let cleaned: String = joined.chars().filter(|c| !c.is_control()).collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        UNTITLED.to_string()
    } else {
        trimmed.to_string()
    }
}

fn normalize_newlines(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

/// The length of the longest run of backticks in `text` (0 when there is none).
fn longest_backtick_run(text: &str) -> usize {
    let mut longest = 0usize;
    let mut run = 0usize;
    for c in text.chars() {
        if c == '`' {
            run += 1;
            longest = longest.max(run);
        } else {
            run = 0;
        }
    }
    longest
}

/// A backtick fence longer than any backtick run in `text` (at least three).
fn fence_for(text: &str) -> String {
    "`".repeat(longest_backtick_run(text).max(2) + 1)
}

/// A Markdown code span that holds `text` exactly: the delimiter is one backtick longer than any
/// backtick run inside, and a value that starts or ends with a backtick is padded with a space.
fn code_span(text: &str) -> String {
    let ticks = "`".repeat(longest_backtick_run(text) + 1);
    if text.starts_with('`') || text.ends_with('`') {
        format!("{ticks} {text} {ticks}")
    } else {
        format!("{ticks}{text}{ticks}")
    }
}

/// Whitespace runs collapsed to one space and control characters removed, so a value is one line.
fn one_line(text: &str) -> String {
    let joined = text
        .split(char::is_whitespace)
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    joined.chars().filter(|c| !c.is_control()).collect()
}

fn non_empty_line(text: Option<&str>) -> Option<String> {
    text.map(one_line).filter(|s| !s.is_empty())
}

/// How an address reads in `message.md`: `Name <email>`, the name alone, or the email alone.
/// The email shown is the SMTP address when there is one, else `PidTagEmailAddress` only when
/// the address type is `SMTP` (or absent); an `EX` address is an Exchange distinguished name,
/// not something a reader can use, so it is left to `metadata.json`.
fn address_text(address: &Address) -> String {
    let name = non_empty_line(address.display_name.as_deref());
    let email = non_empty_line(address.smtp_address.as_deref()).or_else(|| {
        let usable = match address.address_type.as_deref() {
            None => true,
            Some(kind) => kind.eq_ignore_ascii_case("SMTP"),
        };
        if usable {
            non_empty_line(address.email_address.as_deref())
        } else {
            None
        }
    });
    match (name, email) {
        (Some(n), Some(e)) if n == e => e,
        (Some(n), Some(e)) => format!("{n} <{e}>"),
        (Some(n), None) => n,
        (None, Some(e)) => e,
        (None, None) => "(unknown)".to_string(),
    }
}

/// The date shown for a message: the submit (sent) time, else the delivery time, as UTC.
fn envelope_date_utc(envelope: &Envelope) -> Option<String> {
    envelope
        .submit_time
        .or(envelope.delivery_time)
        .and_then(filetime_to_utc)
}

/// A FILETIME (100 ns ticks since 1601-01-01 UTC) as `YYYY-MM-DDTHH:MM:SSZ`; `None` for a
/// negative value or a year beyond 9999 (not representable in four digits).
pub(crate) fn filetime_to_utc(ticks: i64) -> Option<String> {
    if ticks < 0 {
        return None;
    }
    let seconds = ticks / 10_000_000;
    let days_since_1601 = seconds.div_euclid(86_400);
    let second_of_day = seconds.rem_euclid(86_400);
    // Days from 1601-01-01 to 1970-01-01.
    let days_since_1970 = days_since_1601 - 134_774;
    let (year, month, day) = civil_from_days(days_since_1970);
    if year > 9999 {
        return None;
    }
    let hour = second_of_day / 3600;
    let minute = (second_of_day % 3600) / 60;
    let second = second_of_day % 60;
    Some(format!(
        "{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z"
    ))
}

/// Civil date from days since 1970-01-01 (Howard Hinnant's algorithm).
fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    (if month <= 2 { year + 1 } else { year }, month, day)
}

/// The header lines shown under the heading: only what the message has, in a fixed order.
fn envelope_lines(envelope: &Envelope) -> Vec<String> {
    let mut lines = Vec::new();
    if let Some(sender) = &envelope.sender {
        lines.push(format!("- **From:** {}", code_span(&address_text(sender))));
    }
    if let Some(represented) = &envelope.sent_representing {
        lines.push(format!(
            "- **On behalf of:** {}",
            code_span(&address_text(represented))
        ));
    }
    for (kind, label) in [
        (RecipientKind::To, "To"),
        (RecipientKind::Cc, "Cc"),
        (RecipientKind::Bcc, "Bcc"),
    ] {
        let items: Vec<String> = envelope
            .recipients
            .iter()
            .filter(|r| r.kind == kind)
            .map(|r| code_span(&address_text(&r.address)))
            .collect();
        if !items.is_empty() {
            lines.push(format!("- **{label}:** {}", items.join(", ")));
        }
    }
    if let Some(date) = envelope_date_utc(envelope) {
        lines.push(format!("- **Date:** {date}"));
    }
    match envelope.importance {
        None | Some(1) => {}
        Some(0) => lines.push("- **Importance:** low".to_string()),
        Some(2) => lines.push("- **Importance:** high".to_string()),
        Some(n) => lines.push(format!("- **Importance:** unknown ({n})")),
    }
    match envelope.sensitivity {
        None | Some(0) => {}
        Some(1) => lines.push("- **Sensitivity:** personal".to_string()),
        Some(2) => lines.push("- **Sensitivity:** private".to_string()),
        Some(3) => lines.push("- **Sensitivity:** company confidential".to_string()),
        Some(n) => lines.push(format!("- **Sensitivity:** unknown ({n})")),
    }
    lines
}

// =============================================================================
// The body: selection, conversion, kept originals
// =============================================================================

/// One original body file to write next to `message.md`: a byte copy of source content.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct OriginalFile {
    pub(crate) name: &'static str,
    pub(crate) bytes: Vec<u8>,
    pub(crate) note: Option<&'static str>,
}

/// Everything the body contributes to one message, computed once so `message.md`,
/// `metadata.json`, the kept files, and the report all agree (and the converter runs once).
#[derive(Debug, Clone)]
pub(crate) struct BodyOutcome {
    pub(crate) rendered: Rendered,
    /// `body.html`, `body.rtf`, `body.txt`, in that order, each only if that form exists.
    pub(crate) originals: Vec<OriginalFile>,
    pub(crate) cid_total: u64,
    pub(crate) cid_distinct: u64,
    /// What became of the `cid:` links once the attachments were staged
    /// ([`link_cid_references`]); zero until then.
    pub(crate) cid_links: CidLinks,
}

/// Selects, converts, and collects the originals, with the production converter.
pub(crate) fn body_outcome(forms: &BodyForms) -> BodyOutcome {
    body_outcome_with(forms, &convert_html_isolated)
}

/// [`body_outcome`] with the converter supplied (so layout and failure paths can be tested).
pub(crate) fn body_outcome_with(
    forms: &BodyForms,
    convert: &dyn Fn(&str) -> Result<String, ConversionFailed>,
) -> BodyOutcome {
    // Decoding is contained once per message, not once per string: a contained call at the
    // outermost level swaps the global panic hook (ADR, decision 8). A panic is recorded as a
    // failed conversion and the plain-text body, if any, is used.
    let selection = run_contained(|| select_body(forms)).unwrap_or_else(|| failed_selection(forms));
    let rendered = render_with(&selection, convert);
    let originals = original_files(forms, &selection);
    let (cid_total, cid_distinct) = rendered
        .markdown
        .as_deref()
        .map_or((0, 0), count_cid_references);
    BodyOutcome {
        rendered,
        originals,
        cid_total,
        cid_distinct,
        cid_links: CidLinks::default(),
    }
}

/// The original body files (body ADR, decision 2): each form that exists (present and not
/// zero-length), whether or not it was selected. `body.html` is the native HTML as stored; when
/// there is none, the HTML recovered from the RTF (UTF-8). Never altered.
fn original_files(forms: &BodyForms, selection: &Selection) -> Vec<OriginalFile> {
    let mut files = Vec::new();
    let native = forms.native_html.as_ref().filter(|bytes| !bytes.is_empty());
    let recovered = if selection.source == BodySource::RtfHtml {
        selection.html.as_deref()
    } else {
        None
    };
    match (native, recovered) {
        (Some(bytes), _) => files.push(OriginalFile {
            name: BODY_HTML_NAME,
            bytes: bytes.clone(),
            note: Some(NOTE_AS_STORED),
        }),
        (None, Some(html)) => files.push(OriginalFile {
            name: BODY_HTML_NAME,
            bytes: html.as_bytes().to_vec(),
            note: Some(NOTE_RECOVERED_FROM_RTF),
        }),
        (None, None) => {}
    }
    if let Some(rtf) = forms.rtf.as_ref().filter(|bytes| !bytes.is_empty()) {
        files.push(OriginalFile {
            name: BODY_RTF_NAME,
            bytes: rtf.clone(),
            note: None,
        });
    }
    if let Some(text) = forms.plain_text.as_ref().filter(|text| !text.is_empty()) {
        files.push(OriginalFile {
            name: BODY_TXT_NAME,
            bytes: text.as_bytes().to_vec(),
            note: None,
        });
    }
    files
}

pub(crate) fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

/// `message.md`: a heading with the subject, a list of the envelope fields the message has (each
/// value in a code span so nothing in it is interpreted as Markdown), then the body. An HTML
/// source's Markdown follows as converted (LF line endings, no leading or trailing blank lines,
/// one final newline); a plain-text source is written verbatim inside a code fence longer than
/// any backtick run in it. A message with no envelope fields and no body is the heading alone.
#[cfg(test)]
pub(crate) fn render_message_md(content: &MessageContent, outcome: &BodyOutcome) -> String {
    render_message_md_linked(content, outcome, None)
}

/// [`render_message_md`] with the converted Markdown replaced by `linked` when it is given: the
/// Markdown after [`link_cid_references`] rewrote its `cid:` links. Nothing else changes.
pub(crate) fn render_message_md_linked(
    content: &MessageContent,
    outcome: &BodyOutcome,
    linked: Option<&str>,
) -> String {
    let mut out = format!("# {}\n", title_for(content.subject.as_deref()));
    let lines = envelope_lines(&content.envelope);
    if !lines.is_empty() {
        out.push('\n');
        for line in &lines {
            out.push_str(line);
            out.push('\n');
        }
    }
    if let Some(markdown) = linked.or(outcome.rendered.markdown.as_deref()) {
        let normalized = normalize_newlines(markdown);
        let body = normalized.trim_start_matches('\n').trim_end();
        if !body.is_empty() {
            out.push('\n');
            out.push_str(body);
            out.push('\n');
        }
    } else if let Some(text) = &outcome.rendered.plain_text {
        let normalized = normalize_newlines(text);
        let body = normalized.trim_end_matches('\n');
        let fence = fence_for(body);
        out.push('\n');
        out.push_str(&fence);
        out.push_str("text\n");
        out.push_str(body);
        out.push('\n');
        out.push_str(&fence);
        out.push('\n');
    }
    out
}

/// What became of the `cid:` links of one message (M4f-2b). Counts only.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct CidLinks {
    /// Links rewritten to `attachments/<file>`.
    pub(crate) rewritten: u64,
    /// Links whose content ID no attachment of the message has.
    pub(crate) unresolved_no_attachment: u64,
    /// Links whose content ID some attachment has, but none of those was extracted.
    pub(crate) unresolved_not_extracted: u64,
    /// Links whose content ID more than one extracted attachment has (or that overlap a link
    /// already rewritten, which only text that is not a real link can do).
    pub(crate) unresolved_ambiguous: u64,
    /// Attachments marked `inline`: some link in the body names their content ID.
    pub(crate) inline_attachments: u64,
}

impl CidLinks {
    /// Links left as written, whatever the reason.
    pub(crate) fn unresolved(&self) -> u64 {
        self.unresolved_no_attachment + self.unresolved_not_extracted + self.unresolved_ambiguous
    }
}

/// The result of [`link_cid_references`].
pub(crate) struct Linked {
    /// The Markdown with its links rewritten; `None` when nothing was rewritten (use the
    /// original).
    pub(crate) markdown: Option<String>,
    pub(crate) links: CidLinks,
}

/// Resolves the `cid:` links of one message's converted Markdown against its attachment records
/// (body ADR decision 9 and the attachment ADR's M4f-2 decisions): a link is rewritten to
/// `attachments/<file>` only when exactly one *extracted* attachment has that content ID
/// (compared by [`content_id_key`]); otherwise it stays as written and is counted by reason.
/// Every attachment whose content ID is named by some link is marked `inline`, rewritten or not.
/// `body.html` and the other kept originals are never touched; only the Markdown is rewritten.
pub(crate) fn link_cid_references(
    markdown: Option<&str>,
    attachments: &mut [AttachmentRecord],
) -> Linked {
    let keys: Vec<String> = attachments
        .iter()
        .map(|record| {
            record
                .content_id
                .as_deref()
                .map(content_id_key)
                .unwrap_or_default()
        })
        .collect();
    let mut inline = vec![false; attachments.len()];
    let mut links = CidLinks::default();
    let mut replacements: Vec<(usize, usize, String)> = Vec::new();
    let mut last_end = 0usize;

    for reference in markdown.map(find_cid_references).unwrap_or_default() {
        let key = content_id_key(&reference.id);
        let matching: Vec<usize> = if key.is_empty() {
            Vec::new()
        } else {
            keys.iter()
                .enumerate()
                .filter(|(_, candidate)| **candidate == key)
                .map(|(index, _)| index)
                .collect()
        };
        for &index in &matching {
            inline[index] = true;
        }
        let extracted: Vec<&str> = matching
            .iter()
            .filter_map(|&index| {
                let record = &attachments[index];
                if record.status == ATTACHMENT_EXTRACTED {
                    record.file.as_deref()
                } else {
                    None
                }
            })
            .collect();
        match (matching.len(), extracted.len()) {
            (0, _) => links.unresolved_no_attachment += 1,
            (_, 0) => links.unresolved_not_extracted += 1,
            (_, 1) if reference.start >= last_end => {
                replacements.push((
                    reference.start,
                    reference.end,
                    attachment_link(extracted[0]),
                ));
                last_end = reference.end;
                links.rewritten += 1;
            }
            _ => links.unresolved_ambiguous += 1,
        }
    }

    for (record, flagged) in attachments.iter_mut().zip(&inline) {
        record.inline = *flagged;
    }
    links.inline_attachments = inline.iter().filter(|flagged| **flagged).count() as u64;
    let markdown = match (markdown, replacements.is_empty()) {
        (Some(text), false) => Some(replace_ranges(text, &replacements)),
        _ => None,
    };
    Linked { markdown, links }
}

fn address_record(address: &Address) -> AddressRecord {
    AddressRecord {
        display_name: address.display_name.clone(),
        address_type: address.address_type.clone(),
        email_address: address.email_address.clone(),
        smtp_address: address.smtp_address.clone(),
    }
}

fn hex_lower(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn envelope_record(envelope: &Envelope) -> EnvelopeRecord {
    EnvelopeRecord {
        sender: envelope.sender.as_ref().map(address_record),
        sent_representing: envelope.sent_representing.as_ref().map(address_record),
        recipients: envelope
            .recipients
            .iter()
            .map(|r| RecipientRecord {
                kind: match r.kind {
                    RecipientKind::To => RECIPIENT_TO,
                    RecipientKind::Cc => RECIPIENT_CC,
                    RecipientKind::Bcc => RECIPIENT_BCC,
                },
                address: address_record(&r.address),
            })
            .collect(),
        recipients_unlisted: envelope.recipients_unlisted,
        submit_time_filetime: envelope.submit_time,
        delivery_time_filetime: envelope.delivery_time,
        date_utc: envelope_date_utc(envelope),
        importance: envelope.importance,
        sensitivity: envelope.sensitivity,
        conversation_topic: envelope.conversation_topic.clone(),
        conversation_index_hex: envelope.conversation_index.as_deref().map(hex_lower),
        transport_headers: envelope.transport_headers.clone(),
    }
}

fn body_record(forms: &BodyForms, outcome: &BodyOutcome) -> BodyRecord {
    BodyRecord {
        source: outcome.rendered.source.label(),
        converter: outcome.rendered.markdown.as_ref().map(|_| ConverterRecord {
            name: CONVERTER_NAME,
            version: CONVERTER_VERSION,
        }),
        preprocessing: outcome.rendered.preprocessing.clone(),
        internet_codepage: forms.native_html_code_page,
        decoding: outcome
            .rendered
            .decoding
            .as_ref()
            .map(|decoding| DecodingRecord {
                code_pages: decoding.code_pages.iter().copied().collect(),
                replaced_code_pages: decoding.replaced_code_pages.iter().copied().collect(),
            }),
        rtf_kind: outcome.rendered.rtf_kind.map(|kind| kind.label()),
        originals: outcome
            .originals
            .iter()
            .map(|original| OriginalRecord {
                file: original.name,
                bytes: original.bytes.len() as u64,
                sha256: sha256_hex(&original.bytes),
                note: original.note,
            })
            .collect(),
        cid_references: CidRecord {
            total: outcome.cid_total,
            distinct: outcome.cid_distinct,
            rewritten: outcome.cid_links.rewritten,
            unresolved_no_attachment: outcome.cid_links.unresolved_no_attachment,
            unresolved_not_extracted: outcome.cid_links.unresolved_not_extracted,
            unresolved_ambiguous: outcome.cid_links.unresolved_ambiguous,
        },
        loss: outcome
            .rendered
            .loss
            .iter()
            .map(|loss| LossRecord {
                reason: loss.reason.label(),
                count: loss.count,
            })
            .collect(),
        kept_files_exempt_from_file_rules: true,
    }
}

/// `metadata.json`. The status is `complete` when nothing in scope is missing and every normal
/// output form was produced, and `partial` when `status_reasons` lists a gap: some attachments
/// may not be extracted, and a formatted body may have fallen back to plain text. What no export
/// keeps at all is declared once, in the root `folder.json` `scope`, not on each message.
/// `attachments_not_extracted` is listed when any attachment's status is other than `extracted`
/// (the per-attachment records say which and why).
/// `formatted_bodies_not_converted` is listed only when an HTML or RTF form existed and the body
/// used ended up plain text or none (a failed conversion, an unusable RTF, or an RTF that could
/// not be decompressed); a converted body no longer carries it (body ADR, decision 4).
pub(crate) fn message_metadata(
    source_file: &str,
    content: &MessageContent,
    outcome: &BodyOutcome,
    directory: NameRecord,
    attachments: Vec<AttachmentRecord>,
) -> MessageMetadata {
    let forms = &content.bodies;
    let body_form_unreadable = content.body_form_unreadable || forms.rtf_decompression_failed;
    let formatted_form_existed =
        forms.native_html.is_some() || forms.rtf.is_some() || body_form_unreadable;
    let fell_back = matches!(
        outcome.rendered.source,
        BodySource::PlainText | BodySource::None
    );
    let attachments_not_extracted = attachments
        .iter()
        .filter(|a| a.status != ATTACHMENT_EXTRACTED)
        .count();
    let mut status_reasons: Vec<&'static str> = Vec::new();
    // Pushed in the registry's order.
    if content.envelope.recipients_incomplete {
        status_reasons.push(REASON_RECIPIENTS_INCOMPLETE);
    }
    if attachments_not_extracted > 0 {
        status_reasons.push(REASON_ATTACHMENTS_NOT_EXTRACTED);
    }
    if body_form_unreadable {
        status_reasons.push(REASON_BODY_FORM_UNREADABLE);
    }
    if formatted_form_existed && fell_back {
        status_reasons.push(REASON_FORMATTED_BODIES_NOT_CONVERTED);
    }
    let mut meta = MessageMetadata {
        schema_version: SCHEMA_VERSION,
        kind: KIND_MESSAGE,
        source_file: source_file.to_string(),
        pst_identity: None,
        subject: content.subject.clone(),
        internet_message_id: content.internet_message_id.clone(),
        time_filetime: content.time_filetime,
        directory,
        body: Some(body_record(forms, outcome)),
        envelope: Some(envelope_record(&content.envelope)),
        attachments_not_extracted: Some(attachments_not_extracted),
        attachments: Some(attachments),
        content_sha256: None,
        status: if status_reasons.is_empty() {
            STATUS_COMPLETE
        } else {
            STATUS_PARTIAL
        },
        status_reasons,
    };
    meta.content_sha256 = content_sha256(&meta);
    meta
}

/// What is known about a message that was not read: what the source tree says of it.
pub(crate) struct Unread<'a> {
    pub(crate) source_file: &'a str,
    pub(crate) subject: Option<&'a str>,
    pub(crate) time_filetime: Option<i64>,
    pub(crate) directory: NameRecord,
}

/// The `metadata.json` of a top-level message that could not be read.
pub(crate) fn failed_metadata(
    unread: Unread<'_>,
    pst_identity: Option<PstIdentity>,
) -> MessageMetadata {
    let mut meta = unread_metadata(unread, STATUS_FAILED, REASON_MESSAGE_UNREADABLE);
    meta.pst_identity = pst_identity;
    meta
}

/// The `metadata.json` of an embedded message the planner would not nest any deeper.
pub(crate) fn capped_metadata(unread: Unread<'_>, direct_attachments: usize) -> MessageMetadata {
    let mut meta = unread_metadata(unread, STATUS_PARTIAL, REASON_DEPTH_CAPPED);
    meta.kind = KIND_EMBEDDED_MESSAGE;
    meta.attachments_not_extracted = Some(direct_attachments);
    meta
}

/// The one field set for a message whose sections were not read: they are `null`.
fn unread_metadata(
    unread: Unread<'_>,
    status: &'static str,
    reason: &'static str,
) -> MessageMetadata {
    MessageMetadata {
        schema_version: SCHEMA_VERSION,
        kind: KIND_MESSAGE,
        source_file: unread.source_file.to_string(),
        pst_identity: None,
        subject: unread.subject.map(str::to_string),
        internet_message_id: None,
        time_filetime: unread.time_filetime,
        directory: unread.directory,
        body: None,
        envelope: None,
        attachments_not_extracted: None,
        attachments: None,
        content_sha256: None,
        status,
        status_reasons: vec![reason],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Recipient;
    use crate::vocab::{ATTACHMENT_FAILED, ATTACHMENT_NOT_EXTRACTED};

    const ENCAPSULATED: &[u8] = br"{\rtf1\ansi\ansicpg1252\fromhtml1 \deff0{\fonttbl{\f0\fswiss\fcharset0 Arial;}}{\*\htmltag64}{\*\htmltag84 <b>}Hello{\*\htmltag92 </b>}}";
    const PLAIN_RTF: &[u8] = br"{\rtf1\ansi Hello}";

    /// A message whose envelope holds only a delivery time (what the synthetic `.msg` files built
    /// by the export tests carry), so the pure renderer and a real export can share goldens.
    fn content(subject: Option<&str>, plain: Option<&str>) -> MessageContent {
        let mut c = bare(subject, plain);
        c.envelope.delivery_time = Some(133_000_000_000_000_000);
        c
    }

    /// A message with an empty envelope.
    fn bare(subject: Option<&str>, plain: Option<&str>) -> MessageContent {
        MessageContent {
            subject: subject.map(str::to_string),
            internet_message_id: None,
            time_filetime: Some(133_000_000_000_000_000),
            bodies: BodyForms {
                plain_text: plain.map(str::to_string),
                ..BodyForms::default()
            },
            envelope: Envelope::default(),
            attachments: Vec::new(),
            body_form_unreadable: false,
        }
    }

    fn md(c: &MessageContent) -> String {
        render_message_md(c, &body_outcome(&c.bodies))
    }

    /// `n` attachment records that were not extracted.
    fn unextracted(n: usize) -> Vec<AttachmentRecord> {
        (0..n)
            .map(|_| AttachmentRecord {
                name: NameRecord {
                    original: String::new(),
                    adjustments: vec![],
                },
                method: "ole",
                method_code: Some(6),
                content_id: None,
                inline: false,
                status: ATTACHMENT_NOT_EXTRACTED,
                reason: Some("ole_object"),
                file: None,
                bytes: None,
                sha256: None,
                message_content_sha256: None,
            })
            .collect()
    }

    fn meta_for(c: &MessageContent, original: &str, attachments: usize) -> MessageMetadata {
        message_metadata(
            "m.msg",
            c,
            &body_outcome(&c.bodies),
            NameRecord {
                original: original.to_string(),
                adjustments: vec![],
            },
            unextracted(attachments),
        )
    }

    fn addr(
        name: Option<&str>,
        kind: Option<&str>,
        email: Option<&str>,
        smtp: Option<&str>,
    ) -> Address {
        Address {
            display_name: name.map(str::to_string),
            address_type: kind.map(str::to_string),
            email_address: email.map(str::to_string),
            smtp_address: smtp.map(str::to_string),
        }
    }

    /// A message that exercises every envelope field.
    fn full_envelope_content() -> MessageContent {
        let mut c = bare(Some("Budget review"), Some("Please review."));
        c.envelope = Envelope {
            sender: Some(addr(
                Some("Alice Sender"),
                Some("SMTP"),
                Some("alice@example.com"),
                Some("alice@example.com"),
            )),
            sent_representing: None,
            recipients: vec![
                Recipient {
                    kind: RecipientKind::To,
                    address: addr(
                        Some("Bob Receiver"),
                        Some("SMTP"),
                        None,
                        Some("bob@example.com"),
                    ),
                },
                Recipient {
                    kind: RecipientKind::To,
                    address: addr(None, Some("SMTP"), Some("carol@example.com"), None),
                },
                Recipient {
                    kind: RecipientKind::Cc,
                    address: addr(Some("Dan"), Some("EX"), Some("/O=EX/CN=DAN"), None),
                },
                Recipient {
                    kind: RecipientKind::Bcc,
                    address: addr(Some("Eve"), None, None, Some("eve@example.com")),
                },
            ],
            recipients_unlisted: 1,
            submit_time: Some(133_000_000_000_000_000),
            delivery_time: Some(133_000_000_100_000_000),
            importance: Some(2),
            sensitivity: Some(2),
            conversation_topic: Some("Budget review".to_string()),
            conversation_index: Some(vec![0x01, 0xAB, 0xCD]),
            transport_headers: Some("Received: from x\r\nSubject: Budget review".to_string()),
            recipients_incomplete: false,
        };
        c
    }

    /// Golden files are compared with line endings normalized, in case a checkout converted them.
    fn lf(s: &str) -> String {
        s.replace("\r\n", "\n")
    }

    fn html_content(html: &[u8]) -> MessageContent {
        let mut c = content(Some("S"), None);
        c.bodies.native_html = Some(html.to_vec());
        c
    }

    #[test]
    fn titles_collapse_whitespace_and_fall_back() {
        assert_eq!(
            title_for(Some("  Re:\tHello \n World  ")),
            "Re: Hello World"
        );
        assert_eq!(title_for(Some("a\u{1}b")), "ab");
        assert_eq!(title_for(Some(" \t\n")), "(no subject)");
        assert_eq!(title_for(None), "(no subject)");
    }

    #[test]
    fn fences_are_longer_than_any_backtick_run_in_the_body() {
        assert_eq!(fence_for("plain"), "```");
        assert_eq!(fence_for("a ``` b"), "````");
        assert_eq!(fence_for("`` and ````` and `"), "``````");
    }

    #[test]
    fn the_message_markdown_matches_the_committed_golden_file() {
        let c = content(Some("Hello World"), Some("Line one\r\nLine two\r\n"));
        assert_eq!(md(&c), lf(include_str!("../tests/golden/hello/message.md")));
    }

    #[test]
    fn the_message_metadata_matches_the_committed_golden_file() {
        let c = content(Some("Hello World"), Some("Line one\r\nLine two\r\n"));
        let json = to_json(&meta_for(&c, "Hello World", 0)).unwrap();
        assert_eq!(
            json,
            lf(include_str!("../tests/golden/hello/metadata.json"))
        );
    }

    #[test]
    fn a_message_without_plain_text_is_the_heading_alone() {
        assert_eq!(md(&bare(Some("Only a title"), None)), "# Only a title\n");
        // A zero-length plain body is no body.
        assert_eq!(md(&bare(None, Some(""))), "# (no subject)\n");
    }

    #[test]
    fn a_body_with_backticks_and_bare_carriage_returns_is_preserved_verbatim() {
        let c = bare(Some("S"), Some("a ``` b\rsecond\n\n"));
        assert_eq!(md(&c), "# S\n\n````text\na ``` b\nsecond\n````\n");
    }

    #[test]
    fn converted_markdown_follows_the_envelope_normalized() {
        let c = html_content(b"<p>x</p>");
        let outcome = body_outcome_with(&c.bodies, &|_| {
            Ok("\n\r\nFirst\r\n\r\nSecond  \r\n\n\n".to_string())
        });
        assert_eq!(
            render_message_md(&c, &outcome),
            "# S\n\n- **Date:** 2022-06-18T04:26:40Z\n\nFirst\n\nSecond\n"
        );
    }

    #[test]
    fn blank_converted_markdown_leaves_the_heading_and_envelope_only() {
        let c = html_content(b"<p>x</p>");
        let outcome = body_outcome_with(&c.bodies, &|_| Ok("  \n".to_string()));
        assert_eq!(
            render_message_md(&c, &outcome),
            "# S\n\n- **Date:** 2022-06-18T04:26:40Z\n"
        );
    }

    #[test]
    fn a_failed_conversion_falls_back_to_the_fenced_plain_text() {
        let mut c = html_content(b"<p>x</p>");
        c.bodies.plain_text = Some("fallback".to_string());
        let outcome = body_outcome_with(&c.bodies, &|_| Err(ConversionFailed));
        assert_eq!(
            render_message_md(&c, &outcome),
            "# S\n\n- **Date:** 2022-06-18T04:26:40Z\n\n```text\nfallback\n```\n"
        );
        let meta = message_metadata(
            "m.msg",
            &c,
            &outcome,
            NameRecord {
                original: "S".to_string(),
                adjustments: vec![],
            },
            Vec::new(),
        );
        assert_eq!(meta.body.as_ref().expect("body").source, "plain_text");
        assert!(meta.body.as_ref().expect("body").converter.is_none());
        assert_eq!(meta.body.as_ref().expect("body").loss.len(), 1);
        assert_eq!(
            meta.body.as_ref().expect("body").loss[0].reason,
            "html_conversion_failed"
        );
        assert!(
            meta.status_reasons
                .contains(&"formatted_bodies_not_converted")
        );
    }

    #[test]
    fn a_converted_body_records_the_converter_and_drops_the_status_reason() {
        let c = html_content(b"<style>p{}</style><p>x</p>");
        let outcome = body_outcome_with(&c.bodies, &|_| Ok("x".to_string()));
        let meta = message_metadata(
            "m.msg",
            &c,
            &outcome,
            NameRecord {
                original: "S".to_string(),
                adjustments: vec![],
            },
            Vec::new(),
        );
        assert_eq!(meta.body.as_ref().expect("body").source, "native_html");
        let converter = meta
            .body
            .as_ref()
            .expect("body")
            .converter
            .as_ref()
            .unwrap();
        assert_eq!((converter.name, converter.version), ("htmd", "0.5.4"));
        assert_eq!(
            meta.body.as_ref().expect("body").preprocessing,
            vec!["style"]
        );
        assert!(meta.status_reasons.is_empty());
        assert_eq!(meta.status, "complete");
    }

    #[test]
    fn originals_are_kept_verbatim_with_sizes_and_hashes() {
        let mut c = content(Some("S"), Some("caf\u{e9}"));
        c.bodies.native_html = Some(b"<p>caf\xe9</p>".to_vec());
        c.bodies.native_html_code_page = Some(1252);
        c.bodies.rtf = Some(ENCAPSULATED.to_vec());
        let outcome = body_outcome_with(&c.bodies, &|_| Ok("caf\u{e9}".to_string()));
        let names: Vec<&str> = outcome.originals.iter().map(|o| o.name).collect();
        assert_eq!(names, vec!["body.html", "body.rtf", "body.txt"]);
        assert_eq!(outcome.originals[0].bytes, b"<p>caf\xe9</p>");
        assert_eq!(outcome.originals[0].note, Some("as_stored"));
        assert_eq!(outcome.originals[1].bytes, ENCAPSULATED);
        assert_eq!(outcome.originals[2].bytes, "caf\u{e9}".as_bytes());

        let record = body_record(&c.bodies, &outcome);
        assert_eq!(record.internet_codepage, Some(1252));
        assert_eq!(record.originals[0].bytes, 11);
        assert_eq!(record.originals[0].sha256, sha256_hex(b"<p>caf\xe9</p>"));
        assert!(record.kept_files_exempt_from_file_rules);
    }

    #[test]
    fn the_hash_function_matches_a_known_vector() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn html_recovered_from_the_rtf_is_kept_when_there_is_no_native_html() {
        let mut c = content(Some("S"), None);
        c.bodies.rtf = Some(ENCAPSULATED.to_vec());
        let outcome = body_outcome_with(&c.bodies, &|_| Ok("**Hello**".to_string()));
        assert_eq!(outcome.rendered.source, BodySource::RtfHtml);
        assert_eq!(outcome.originals.len(), 2);
        assert_eq!(outcome.originals[0].name, "body.html");
        assert_eq!(outcome.originals[0].bytes, b"<b>Hello</b>");
        assert_eq!(
            outcome.originals[0].note,
            Some("recovered_from_rtf_charset_declaration_stale")
        );
        assert_eq!(outcome.originals[1].name, "body.rtf");
    }

    #[test]
    fn native_html_is_kept_even_when_the_rtf_html_was_selected() {
        let mut c = content(Some("S"), None);
        c.bodies.native_html = Some(b" \r\n ".to_vec());
        c.bodies.rtf = Some(ENCAPSULATED.to_vec());
        let outcome = body_outcome_with(&c.bodies, &|_| Ok("**Hello**".to_string()));
        assert_eq!(outcome.rendered.source, BodySource::RtfHtml);
        assert_eq!(outcome.originals[0].bytes, b" \r\n ");
        assert_eq!(outcome.originals[0].note, Some("as_stored"));
    }

    #[test]
    fn missing_and_zero_length_forms_keep_nothing() {
        let mut c = content(Some("S"), Some(""));
        c.bodies.native_html = Some(Vec::new());
        c.bodies.rtf = Some(Vec::new());
        let outcome = body_outcome_with(&c.bodies, &|_| Ok(String::new()));
        assert!(outcome.originals.is_empty());
        assert!(body_outcome(&BodyForms::default()).originals.is_empty());
    }

    #[test]
    fn a_whitespace_only_plain_body_is_kept_but_not_shown() {
        let c = content(Some("S"), Some(" \r\n"));
        let outcome = body_outcome(&c.bodies);
        assert_eq!(outcome.originals.len(), 1);
        assert_eq!(outcome.originals[0].bytes, b" \r\n");
        assert_eq!(
            render_message_md(&c, &outcome),
            "# S\n\n- **Date:** 2022-06-18T04:26:40Z\n"
        );
    }

    #[test]
    fn cid_references_are_counted_in_the_markdown() {
        let c = html_content(b"<p>x</p>");
        let outcome = body_outcome_with(&c.bodies, &|_| {
            Ok("![a](cid:one@x) ![b](cid:ONE@x) ![c](cid:two@x)".to_string())
        });
        assert_eq!((outcome.cid_total, outcome.cid_distinct), (3, 2));
        let record = body_record(&c.bodies, &outcome);
        assert_eq!(
            (record.cid_references.total, record.cid_references.distinct),
            (3, 2)
        );
    }

    #[test]
    fn gaps_are_listed_as_status_reasons() {
        let mut c = content(Some("S"), None);
        c.bodies.rtf = Some(PLAIN_RTF.to_vec());
        let meta = meta_for(&c, "S", 2);
        assert_eq!(meta.status, "partial");
        assert_eq!(
            meta.status_reasons,
            vec![
                "attachments_not_extracted",
                "formatted_bodies_not_converted"
            ]
        );
        assert_eq!(meta.attachments_not_extracted, Some(2));
        assert_eq!(meta.body.as_ref().expect("body").source, "none");
        assert_eq!(
            meta.body.as_ref().expect("body").loss[0].reason,
            "rtf_not_converted"
        );
        assert_eq!(meta.body.as_ref().expect("body").originals.len(), 1);
        assert_eq!(
            meta.body.as_ref().expect("body").originals[0].file,
            "body.rtf"
        );
    }

    #[test]
    fn extracted_attachments_add_no_status_reason_and_are_recorded() {
        let c = content(Some("S"), Some("x"));
        let mut records = unextracted(1);
        records[0].status = ATTACHMENT_EXTRACTED;
        records[0].reason = None;
        records[0].file = Some("a.pdf".to_string());
        records[0].bytes = Some(3);
        records[0].sha256 = Some(sha256_hex(b"abc"));
        let meta = message_metadata(
            "m.msg",
            &c,
            &body_outcome(&c.bodies),
            NameRecord {
                original: "S".to_string(),
                adjustments: vec![],
            },
            records,
        );
        assert_eq!(meta.attachments_not_extracted, Some(0));
        assert!(meta.status_reasons.is_empty());
        assert_eq!(meta.status, "complete");
        let value: serde_json::Value = serde_json::from_str(&to_json(&meta).unwrap()).unwrap();
        assert_eq!(value["attachments"][0]["status"], "extracted");
        assert_eq!(value["attachments"][0]["file"], "a.pdf");
        assert_eq!(value["attachments"][0]["bytes"], 3);
        assert_eq!(
            value["attachments"][0]["sha256"],
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    // ---- cid links (M4f-2b) ----

    fn linkable(file: Option<&str>, cid: Option<&str>, status: &'static str) -> AttachmentRecord {
        AttachmentRecord {
            name: NameRecord {
                original: String::new(),
                adjustments: vec![],
            },
            method: "by_value",
            method_code: Some(1),
            content_id: cid.map(str::to_string),
            inline: false,
            status,
            reason: None,
            file: file.map(str::to_string),
            bytes: None,
            sha256: None,
            message_content_sha256: None,
        }
    }

    #[test]
    fn a_link_is_rewritten_only_for_exactly_one_extracted_attachment() {
        let mut records = vec![
            linkable(Some("logo.png"), Some("<Logo@x>"), ATTACHMENT_EXTRACTED),
            linkable(Some("a b.png"), Some("pic@x"), ATTACHMENT_EXTRACTED),
            linkable(Some("dup1.png"), Some("dup@x"), ATTACHMENT_EXTRACTED),
            linkable(Some("dup2.png"), Some("DUP@x"), ATTACHMENT_EXTRACTED),
            linkable(None, Some("gone@x"), ATTACHMENT_FAILED),
            linkable(Some("plain.pdf"), None, ATTACHMENT_EXTRACTED),
        ];
        let md = "![l](cid:logo@x) ![p](<cid:PIC@x>) ![d](cid:dup@x) ![g](cid:gone@x) ![n](cid:nothing@x) [t](http://x)";
        let linked = link_cid_references(Some(md), &mut records);
        assert_eq!(
            linked.markdown.as_deref(),
            Some(
                "![l](attachments/logo.png) ![p](attachments/a%20b.png) ![d](cid:dup@x) ![g](cid:gone@x) ![n](cid:nothing@x) [t](http://x)"
            )
        );
        assert_eq!(
            linked.links,
            CidLinks {
                rewritten: 2,
                unresolved_no_attachment: 1,
                unresolved_not_extracted: 1,
                unresolved_ambiguous: 1,
                inline_attachments: 5,
            }
        );
        assert_eq!(linked.links.unresolved(), 3);
        // `total` of the body object is always the rewritten plus the unresolved.
        assert_eq!(count_cid_references(md).0, 5);
        let inline: Vec<bool> = records.iter().map(|r| r.inline).collect();
        assert_eq!(inline, vec![true, true, true, true, true, false]);
    }

    #[test]
    fn a_body_without_cid_references_is_left_alone() {
        let mut records = vec![linkable(Some("a.png"), Some("a@x"), ATTACHMENT_EXTRACTED)];
        let linked = link_cid_references(Some("plain ![x](http://e/a.png)"), &mut records);
        assert!(linked.markdown.is_none());
        assert_eq!(linked.links, CidLinks::default());
        assert!(!records[0].inline);
        let none = link_cid_references(None, &mut records);
        assert!(none.markdown.is_none());
        assert_eq!(none.links, CidLinks::default());
    }

    #[test]
    fn every_occurrence_is_rewritten_and_a_title_after_the_destination_is_kept() {
        let mut records = vec![linkable(Some("a.png"), Some("A@x"), ATTACHMENT_EXTRACTED)];
        let md = "![1](cid:a@x) ![2](<cid:a@X> \"title\") [3](cid:A%40x)";
        let linked = link_cid_references(Some(md), &mut records);
        assert_eq!(
            linked.markdown.as_deref(),
            Some(
                "![1](attachments/a.png) ![2](attachments/a.png \"title\") [3](attachments/a.png)"
            )
        );
        assert_eq!(linked.links.rewritten, 3);
        assert_eq!(linked.links.inline_attachments, 1);
        assert!(records[0].inline);
    }

    #[test]
    fn an_empty_content_id_matches_nothing() {
        let mut records = vec![linkable(Some("a.png"), Some("<>"), ATTACHMENT_EXTRACTED)];
        let linked = link_cid_references(Some("![x](cid:)"), &mut records);
        assert!(linked.markdown.is_none());
        assert_eq!(linked.links.unresolved_no_attachment, 1);
        assert!(!records[0].inline);
    }

    #[test]
    fn linked_markdown_replaces_the_converted_body_in_message_md() {
        let c = html_content(b"<p>x</p>");
        let outcome = body_outcome_with(&c.bodies, &|_| Ok("![a](cid:one@x)".to_string()));
        assert!(render_message_md(&c, &outcome).contains("(cid:one@x)"));
        let linked = render_message_md_linked(&c, &outcome, Some("![a](attachments/a.png)\n"));
        assert!(linked.contains("![a](attachments/a.png)\n"));
        assert!(!linked.contains("cid:"));
    }

    #[test]
    fn the_link_counts_are_recorded_beside_the_reference_counts() {
        let c = html_content(b"<p>x</p>");
        let mut outcome = body_outcome_with(&c.bodies, &|_| {
            Ok("![a](cid:one@x) ![b](cid:two@x)".to_string())
        });
        outcome.cid_links = CidLinks {
            rewritten: 1,
            unresolved_no_attachment: 1,
            ..CidLinks::default()
        };
        let value = serde_json::to_value(body_record(&c.bodies, &outcome)).unwrap();
        let cid = &value["cid_references"];
        assert_eq!(cid["total"], 2);
        assert_eq!(cid["distinct"], 2);
        assert_eq!(cid["rewritten"], 1);
        assert_eq!(cid["unresolved_no_attachment"], 1);
        assert_eq!(cid["unresolved_not_extracted"], 0);
        assert_eq!(cid["unresolved_ambiguous"], 0);
    }

    #[test]
    fn attachment_methods_have_stable_labels() {
        assert_eq!(method_label(None), "unreadable");
        assert_eq!(method_label(Some(0)), "none");
        assert_eq!(method_label(Some(1)), "by_value");
        assert_eq!(method_label(Some(3)), "by_reference_resolve");
        assert_eq!(method_label(Some(5)), "embedded_message");
        assert_eq!(method_label(Some(6)), "ole");
        assert_eq!(method_label(Some(99)), "unrecognized");
    }

    #[test]
    fn an_rtf_that_could_not_be_decompressed_is_recorded() {
        let mut c = content(Some("S"), Some("x"));
        c.bodies.rtf_decompression_failed = true;
        let meta = meta_for(&c, "S", 0);
        assert_eq!(meta.body.as_ref().expect("body").source, "plain_text");
        assert_eq!(meta.body.as_ref().expect("body").loss.len(), 1);
        assert_eq!(
            meta.body.as_ref().expect("body").loss[0].reason,
            "rtf_decompression_failed"
        );
        assert!(
            meta.status_reasons
                .contains(&"formatted_bodies_not_converted")
        );
    }

    #[test]
    fn the_body_object_serializes_in_the_documented_order() {
        let c = content(Some("S"), Some("x"));
        let json = to_json(&meta_for(&c, "S", 0)).unwrap();
        let positions: Vec<usize> = [
            "\"source\": \"plain_text\"",
            "\"converter\"",
            "\"preprocessing\"",
            "\"internet_codepage\"",
            "\"decoding\"",
            "\"originals\"",
            "\"cid_references\"",
            "\"loss\"",
            "\"kept_files_exempt_from_file_rules\"",
        ]
        .iter()
        .map(|key| json.find(key).unwrap_or_else(|| panic!("missing {key}")))
        .collect();
        assert!(positions.windows(2).all(|pair| pair[0] < pair[1]));
    }

    #[test]
    fn the_decoding_object_records_the_pages_in_effect_and_the_pages_with_replaced_bytes() {
        // Native HTML under Windows-1252: an e acute decodes, 0x81 has no mapping.
        let mut c = content(Some("S"), None);
        c.bodies.native_html = Some(b"<p>caf\xe9 \x81</p>".to_vec());
        c.bodies.native_html_code_page = Some(1252);
        let outcome = body_outcome_with(&c.bodies, &|_| Ok("x".to_string()));
        let value = serde_json::to_value(body_record(&c.bodies, &outcome)).unwrap();
        assert_eq!(value["decoding"]["code_pages"], serde_json::json!([1252]));
        assert_eq!(
            value["decoding"]["replaced_code_pages"],
            serde_json::json!([1252])
        );
        assert_eq!(value["loss"].as_array().unwrap().len(), 1);
        assert!(
            value["loss"][0]
                .to_string()
                .contains("undecodable_bytes_replaced")
        );
    }

    #[test]
    fn the_decoding_object_is_null_without_html_and_empty_lists_for_ascii_html() {
        let c = content(Some("S"), Some("plain"));
        let outcome = body_outcome_with(&c.bodies, &|_| Ok("x".to_string()));
        let value = serde_json::to_value(body_record(&c.bodies, &outcome)).unwrap();
        assert!(value["decoding"].is_null());

        let c = html_content(b"<p>x</p>");
        let outcome = body_outcome_with(&c.bodies, &|_| Ok("x".to_string()));
        let value = serde_json::to_value(body_record(&c.bodies, &outcome)).unwrap();
        assert_eq!(value["decoding"]["code_pages"], serde_json::json!([]));
        assert_eq!(
            value["decoding"]["replaced_code_pages"],
            serde_json::json!([])
        );
    }

    #[test]
    fn a_windows_1256_rtf_body_records_its_page() {
        let mut c = content(Some("S"), None);
        c.bodies.rtf = Some(
            br"{\rtf1\ansi\ansicpg1256\fromhtml1 {\*\htmltag64}{\*\htmltag84 <p>\'c7</p>}}"
                .to_vec(),
        );
        let outcome = body_outcome_with(&c.bodies, &|_| Ok("x".to_string()));
        let value = serde_json::to_value(body_record(&c.bodies, &outcome)).unwrap();
        assert_eq!(value["source"], "rtf_html");
        assert_eq!(value["decoding"]["code_pages"], serde_json::json!([1256]));
        assert_eq!(
            value["decoding"]["replaced_code_pages"],
            serde_json::json!([])
        );
        assert!(value["loss"].as_array().unwrap().is_empty());
    }

    #[test]
    fn a_failed_conversion_records_no_decoding() {
        let mut c = html_content(b"<p>x</p>");
        c.bodies.plain_text = Some("fallback".to_string());
        let outcome = body_outcome_with(&c.bodies, &|_| Err(ConversionFailed));
        let value = serde_json::to_value(body_record(&c.bodies, &outcome)).unwrap();
        assert_eq!(value["source"], "plain_text");
        assert!(value["decoding"].is_null());
    }

    #[test]
    fn a_contained_decoding_failure_is_a_failed_conversion_with_the_plain_text_kept() {
        let mut c = html_content(b"<p>x</p>");
        c.bodies.plain_text = Some("fallback".to_string());
        let selection = failed_selection(&c.bodies);
        assert!(selection.decode_failed);
        let rendered = render_with(&selection, &|_| Ok("unused".to_string()));
        assert_eq!(rendered.source, BodySource::PlainText);
        assert_eq!(rendered.plain_text.as_deref(), Some("fallback"));
        assert!(rendered.decoding.is_none());
        assert_eq!(rendered.loss.len(), 1);
    }

    #[test]
    fn adjustment_names_are_the_flags_stable_labels_in_flag_order() {
        let flags: BTreeSet<NameFlag> = [NameFlag::Suffixed, NameFlag::Truncated].into();
        assert_eq!(adjustment_names(&flags), vec!["truncated", "suffixed"]);
    }

    /// `CONVERTER_VERSION` is recorded in every `metadata.json` as provenance, and the exact pin
    /// in `Cargo.toml` is where the truth lives; this keeps the two from drifting apart.
    #[test]
    fn the_recorded_converter_version_is_the_pinned_one() {
        let manifest = include_str!("../Cargo.toml");
        let line = manifest
            .lines()
            .find(|line| line.trim_start().starts_with("htmd"))
            .expect("Cargo.toml pins htmd");
        let pinned = line
            .split('"')
            .nth(1)
            .expect("the htmd line has a quoted version");
        assert_eq!(pinned.strip_prefix('='), Some(CONVERTER_VERSION));
    }

    #[test]
    fn the_scope_lists_what_no_export_keeps_and_what_a_pst_leaves_out() {
        let msg = ScopeRecord::for_source("msg_file");
        assert_eq!(
            msg.properties_not_preserved,
            ["raw_property_bag", "named_properties"]
        );
        assert!(msg.items_not_exported.is_empty());
        let pst = ScopeRecord::for_source("pst_file");
        assert_eq!(pst.properties_not_preserved, msg.properties_not_preserved);
        assert_eq!(
            pst.items_not_exported,
            ["associated_items", "outside_ipm_subtree"]
        );
    }

    #[test]
    fn the_root_renders_in_both_states_with_the_same_identity() {
        let spec = RootSpec {
            record: RootRecord {
                tool: TOOL_NAME,
                tool_version: "0.0.0",
                export_state: crate::vocab::EXPORT_STATE_FINISHED,
                source: SourceRecord {
                    kind: "msg_file",
                    name: "m.msg".to_string(),
                    size_bytes: 10,
                    sha256: None,
                    sha256_scope: "file",
                },
                max_path_units_allowed: 259,
                planned_longest_relative_path_units: 30,
                counts: RootCounts {
                    folders: 0,
                    messages: 1,
                    messages_failed: 0,
                    attachments_extracted: 0,
                    attachment_files_not_written: 0,
                    embedded_messages_extracted: 0,
                    embedded_messages_not_extracted: 0,
                    associated_items_skipped: 0,
                },
                scope: ScopeRecord::for_source("msg_file"),
            },
            children: vec![ChildRecord {
                kind: "message",
                directory_name: "Hello World".to_string(),
            }],
        };
        let done = spec.render(crate::vocab::EXPORT_STATE_FINISHED).unwrap();
        let partial = spec.render(crate::vocab::EXPORT_STATE_IN_PROGRESS).unwrap();
        assert!(done.contains("\"export_state\": \"finished\""));
        assert!(partial.contains("\"export_state\": \"in_progress\""));
        assert!(done.contains("\"kind\": \"archive_root\""));
        assert!(partial.contains("\"kind\": \"archive_root\""));
        assert!(done.contains("\"sha256\": null"));
        assert!(done.ends_with("}\n"));
        assert!(!done.contains('\r'));
    }

    #[test]
    fn file_times_convert_to_utc() {
        assert_eq!(filetime_to_utc(0).as_deref(), Some("1601-01-01T00:00:00Z"));
        assert_eq!(
            filetime_to_utc(116_444_736_000_000_000).as_deref(),
            Some("1970-01-01T00:00:00Z")
        );
        assert_eq!(
            filetime_to_utc(132_223_104_000_000_000).as_deref(),
            Some("2020-01-01T00:00:00Z")
        );
        assert_eq!(
            filetime_to_utc(133_000_000_000_000_000).as_deref(),
            Some("2022-06-18T04:26:40Z")
        );
        // 2020-02-29 (a leap day) at 23:59:59.
        assert_eq!(
            filetime_to_utc(132_274_943_990_000_000).as_deref(),
            Some("2020-02-29T23:59:59Z")
        );
        assert_eq!(filetime_to_utc(-1), None);
        assert_eq!(filetime_to_utc(i64::MAX), None);
    }

    #[test]
    fn code_spans_hold_any_text_exactly() {
        assert_eq!(code_span("a b"), "`a b`");
        assert_eq!(code_span("a`b"), "``a`b``");
        assert_eq!(code_span("`a"), "`` `a ``");
    }

    #[test]
    fn addresses_read_as_name_and_email_without_unusable_exchange_names() {
        let both = addr(Some("Alice"), Some("SMTP"), Some("a@x"), Some("a@x"));
        assert_eq!(address_text(&both), "Alice <a@x>");
        let name_is_email = addr(Some("a@x"), Some("SMTP"), Some("a@x"), None);
        assert_eq!(address_text(&name_is_email), "a@x");
        let exchange = addr(Some("Dan"), Some("EX"), Some("/O=EX/CN=DAN"), None);
        assert_eq!(address_text(&exchange), "Dan");
        let exchange_with_smtp = addr(Some("Dan"), Some("EX"), Some("/O=EX"), Some("d@x"));
        assert_eq!(address_text(&exchange_with_smtp), "Dan <d@x>");
        let email_only = addr(None, None, Some("e@x"), None);
        assert_eq!(address_text(&email_only), "e@x");
        assert_eq!(address_text(&Address::default()), "(unknown)");
        let multi_line = addr(Some("A\r\nB"), None, None, None);
        assert_eq!(address_text(&multi_line), "A B");
    }

    #[test]
    fn the_envelope_markdown_matches_the_committed_golden_file() {
        let md = md(&full_envelope_content());
        assert_eq!(md, lf(include_str!("../tests/golden/envelope/message.md")));
    }

    #[test]
    fn the_envelope_is_recorded_in_the_metadata() {
        let c = full_envelope_content();
        let meta = meta_for(&c, "Budget review", 0);
        let value: serde_json::Value = serde_json::from_str(&to_json(&meta).unwrap()).unwrap();
        let env = &value["envelope"];
        assert_eq!(env["sender"]["display_name"], "Alice Sender");
        assert_eq!(env["sender"]["smtp_address"], "alice@example.com");
        assert!(env["sent_representing"].is_null());
        assert_eq!(env["recipients"].as_array().unwrap().len(), 4);
        assert_eq!(env["recipients"][0]["kind"], "to");
        assert_eq!(env["recipients"][0]["display_name"], "Bob Receiver");
        assert_eq!(env["recipients"][2]["kind"], "cc");
        assert_eq!(env["recipients"][2]["address_type"], "EX");
        assert_eq!(env["recipients"][3]["kind"], "bcc");
        assert_eq!(env["recipients_unlisted"], 1);
        assert_eq!(env["submit_time_filetime"], 133_000_000_000_000_000i64);
        assert_eq!(env["delivery_time_filetime"], 133_000_000_100_000_000i64);
        assert_eq!(env["date_utc"], "2022-06-18T04:26:40Z");
        assert_eq!(env["importance"], 2);
        assert_eq!(env["sensitivity"], 2);
        assert_eq!(env["conversation_topic"], "Budget review");
        assert_eq!(env["conversation_index_hex"], "01abcd");
        assert_eq!(
            env["transport_headers"],
            "Received: from x\r\nSubject: Budget review"
        );
    }

    #[test]
    fn unusual_importance_and_sensitivity_values_are_shown_not_guessed() {
        let mut c = bare(Some("S"), None);
        c.envelope.importance = Some(7);
        c.envelope.sensitivity = Some(9);
        let shown = md(&c);
        assert!(shown.contains("- **Importance:** unknown (7)"));
        assert!(shown.contains("- **Sensitivity:** unknown (9)"));
        c.envelope.importance = Some(1);
        c.envelope.sensitivity = Some(0);
        assert_eq!(md(&c), "# S\n");
    }

    #[test]
    fn a_msg_message_and_folder_record_no_pst_identity() {
        let c = bare(Some("S"), None);
        let json = to_json(&meta_for(&c, "S", 0)).unwrap();
        assert!(!json.contains("pst_identity"));
        let folder = FolderMetadata::folder(
            NameRecord {
                original: "F".to_string(),
                adjustments: vec![],
            },
            vec![],
        );
        assert!(!to_json(&folder).unwrap().contains("pst_identity"));
        // Setting `None` keeps it that way.
        let same = folder.with_pst_identity(None);
        assert!(!to_json(&same).unwrap().contains("pst_identity"));
    }

    #[test]
    fn a_pst_identity_is_written_right_after_the_source_file_and_omits_an_absent_entry_id() {
        let c = bare(Some("S"), None);
        let mut meta = meta_for(&c, "S", 0);
        meta.pst_identity = Some(PstIdentity {
            node_id: 2097188,
            provider_uid: "00112233445566778899aabbccddeeff".to_string(),
            entry_id: None,
        });
        let json = to_json(&meta).unwrap();
        let source = json.find("\"source_file\"").unwrap();
        let identity = json.find("\"pst_identity\"").unwrap();
        let subject = json.find("\"subject\"").unwrap();
        assert!(source < identity && identity < subject);
        assert!(json.contains("\"node_id\": 2097188"));
        assert!(json.contains("\"provider_uid\": \"00112233445566778899aabbccddeeff\""));
        assert!(!json.contains("entry_id"));
    }

    #[test]
    fn a_folder_identity_carries_its_entry_id() {
        let folder = FolderMetadata::folder(
            NameRecord {
                original: "F".to_string(),
                adjustments: vec![],
            },
            vec![],
        )
        .with_pst_identity(Some(PstIdentity {
            node_id: 8226,
            provider_uid: "aa".repeat(16),
            entry_id: Some("00".repeat(24)),
        }));
        let json = to_json(&folder).unwrap();
        assert!(json.contains("\"node_id\": 8226"));
        assert!(json.contains(&format!("\"entry_id\": \"{}\"", "00".repeat(24))));
    }

    #[test]
    fn a_missing_or_unrepresentable_time_shows_no_date() {
        let mut c = bare(Some("S"), None);
        c.envelope.submit_time = Some(i64::MAX);
        assert_eq!(md(&c), "# S\n");
        assert!(envelope_record(&c.envelope).date_utc.is_none());
        assert_eq!(
            envelope_record(&c.envelope).submit_time_filetime,
            Some(i64::MAX)
        );
    }
}
