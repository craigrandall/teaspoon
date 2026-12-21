//! Every closed list of the archive format, in one place.
//!
//! These are the values that `metadata.json` and the root `folder.json` may carry and that a reader
//! may switch on. The registry in `docs/schema/archive-schema-1.md` (section 10) is the normative
//! text; the tests at the bottom read it and compare it with this module, for every list.
//!
//! `PENDING` in the tests names the values that are new at `1.0` and that no code emits yet. It can
//! only shrink, and it must be empty when M4g ends.

/// `root.export_state` while an export is running (and if it was interrupted).
pub(crate) const EXPORT_STATE_IN_PROGRESS: &str = "in_progress";
/// `root.export_state` after an export finished.
pub(crate) const EXPORT_STATE_FINISHED: &str = "finished";

/// `kind` of a `folder.json` below the root; also `children[].kind` for a folder.
pub(crate) const KIND_FOLDER: &str = "folder";
/// `root.source.kind`: one `.msg` file.
pub(crate) const SOURCE_MSG_FILE: &str = "msg_file";
/// `root.source.kind`: a directory of `.msg` files.
pub(crate) const SOURCE_MSG_DIRECTORY: &str = "msg_directory";
/// `root.source.kind`: a PST.
pub(crate) const SOURCE_PST_FILE: &str = "pst_file";
/// `root.source.sha256_scope`: the hash covers the input file.
pub(crate) const HASH_SCOPE_FILE: &str = "file";
/// `root.source.sha256_scope`: the hash covers a listing of the exported `.msg` files.
pub(crate) const HASH_SCOPE_MSG_LISTING: &str = "listing_of_exported_msg_files";

/// `status`: nothing in scope is missing and every normal output form was produced.
pub(crate) const STATUS_COMPLETE: &str = "complete";
/// `status`: something in scope was not captured, or a normal output form fell back.
pub(crate) const STATUS_PARTIAL: &str = "partial";
/// `status`: the message could not be read.
pub(crate) const STATUS_FAILED: &str = "failed";

/// `kind` of the root `folder.json`.
pub(crate) const KIND_ARCHIVE_ROOT: &str = "archive_root";
/// `kind` in the `metadata.json` of a top-level message; also `children[].kind` for a message.
pub(crate) const KIND_MESSAGE: &str = "message";
/// `kind` in the `metadata.json` of an embedded message.
pub(crate) const KIND_EMBEDDED_MESSAGE: &str = "embedded_message";

// `status_reasons[]`, in the registry's order.

/// The message could not be read (`failed` only).
pub(crate) const REASON_MESSAGE_UNREADABLE: &str = "message_unreadable";
/// An embedded message at the nesting cap, not expanded. Also the reason on its parent's
/// attachment record.
pub(crate) const REASON_DEPTH_CAPPED: &str = "embedded_depth_capped";
/// A recipient row, or its type, could not be read, so the recipient list may be short.
pub(crate) const REASON_RECIPIENTS_INCOMPLETE: &str = "recipients_incomplete";
/// At least one attachment record has a status other than `extracted`.
pub(crate) const REASON_ATTACHMENTS_NOT_EXTRACTED: &str = "attachments_not_extracted";
/// A body form exists in the source and was not kept.
pub(crate) const REASON_BODY_FORM_UNREADABLE: &str = "body_form_unreadable";
/// An HTML or RTF form existed but the body in `message.md` is plain text or none.
pub(crate) const REASON_FORMATTED_BODIES_NOT_CONVERTED: &str = "formatted_bodies_not_converted";

/// An attachment's status: its data was written to a file.
pub(crate) const ATTACHMENT_EXTRACTED: &str = "extracted";
/// An attachment's status: not extracted by design (an OLE object, a by-reference attachment, an
/// embedded message that is not read); the `reason` says which.
pub(crate) const ATTACHMENT_NOT_EXTRACTED: &str = "not_extracted";
/// An attachment's status: it is by value but its data was missing, unreadable, or of another
/// length than the source declared; the `reason` says which.
pub(crate) const ATTACHMENT_FAILED: &str = "failed";

// `attachments[].reason`, in the registry's order (`embedded_depth_capped` is
// `REASON_DEPTH_CAPPED`).

pub(crate) const ATTACHMENT_REASON_DATA_STREAM_MISSING: &str = "data_stream_missing";
pub(crate) const ATTACHMENT_REASON_DATA_READ_FAILED: &str = "data_read_failed";
pub(crate) const ATTACHMENT_REASON_DATA_LENGTH_MISMATCH: &str = "data_length_mismatch";
pub(crate) const ATTACHMENT_REASON_METHOD_NONE: &str = "method_none";
pub(crate) const ATTACHMENT_REASON_BY_REFERENCE: &str = "by_reference";
pub(crate) const ATTACHMENT_REASON_OLE_OBJECT: &str = "ole_object";
/// An embedded message in a `.msg` that could not be opened.
pub(crate) const ATTACHMENT_REASON_EMBEDDED_UNREADABLE: &str = "embedded_message_unreadable";
/// An embedded message in a PST, which this reader cannot open.
pub(crate) const ATTACHMENT_REASON_EMBEDDED_UNSUPPORTED: &str = "embedded_message_unsupported";
pub(crate) const ATTACHMENT_REASON_METHOD_UNRECOGNIZED: &str = "method_unrecognized";
pub(crate) const ATTACHMENT_REASON_METHOD_UNREADABLE: &str = "method_unreadable";

/// `root.scope.properties_not_preserved`: message properties that no export keeps.
pub(crate) const SCOPE_PROPERTIES_NOT_PRESERVED: &[&str] =
    &["raw_property_bag", "named_properties"];
/// `root.scope.items_not_exported` for a PST input; an `.msg` input has none.
pub(crate) const SCOPE_ITEMS_NOT_EXPORTED_PST: &[&str] =
    &["associated_items", "outside_ipm_subtree"];

// `attachments[].method`, in the registry's order (`embedded_message` is also a `metadata.kind`
// value; the lists are separate, so it has its own constant).

pub(crate) const METHOD_UNREADABLE: &str = "unreadable";
pub(crate) const METHOD_NONE: &str = "none";
pub(crate) const METHOD_BY_VALUE: &str = "by_value";
pub(crate) const METHOD_BY_REFERENCE: &str = "by_reference";
pub(crate) const METHOD_BY_REFERENCE_RESOLVE: &str = "by_reference_resolve";
pub(crate) const METHOD_BY_REFERENCE_ONLY: &str = "by_reference_only";
pub(crate) const METHOD_EMBEDDED_MESSAGE: &str = "embedded_message";
pub(crate) const METHOD_OLE: &str = "ole";
pub(crate) const METHOD_UNRECOGNIZED: &str = "unrecognized";

// `adjustments[]`, in the registry's order (`naming::NameFlag::label`).

pub(crate) const ADJUSTMENT_RESERVED_CHAR_REPLACED: &str = "reserved_char_replaced";
pub(crate) const ADJUSTMENT_CONTROL_REMOVED: &str = "control_removed";
pub(crate) const ADJUSTMENT_INVISIBLE_REMOVED: &str = "invisible_removed";
pub(crate) const ADJUSTMENT_TRIMMED: &str = "trimmed";
pub(crate) const ADJUSTMENT_DEVICE_NAME_MANGLED: &str = "device_name_mangled";
pub(crate) const ADJUSTMENT_TILDE_REPLACED: &str = "tilde_replaced";
pub(crate) const ADJUSTMENT_EMPTY_FALLBACK: &str = "empty_fallback";
pub(crate) const ADJUSTMENT_TRUNCATED: &str = "truncated";
pub(crate) const ADJUSTMENT_SUFFIXED: &str = "suffixed";
pub(crate) const ADJUSTMENT_DEPTH_CAPPED: &str = "depth_capped";
pub(crate) const ADJUSTMENT_SPECIAL_NAME_PROTECTED: &str = "special_name_protected";

// `body.source` (`body::BodySource::label`).

pub(crate) const BODY_SOURCE_NATIVE_HTML: &str = "native_html";
pub(crate) const BODY_SOURCE_RTF_HTML: &str = "rtf_html";
pub(crate) const BODY_SOURCE_PLAIN_TEXT: &str = "plain_text";
pub(crate) const BODY_SOURCE_NONE: &str = "none";

// `body.preprocessing[]`, in the registry's order (`body::Applied::labels`).

pub(crate) const PREPROCESSING_COMMENTS: &str = "comments";
pub(crate) const PREPROCESSING_STYLE: &str = "style";
pub(crate) const PREPROCESSING_SCRIPT: &str = "script";
pub(crate) const PREPROCESSING_TITLE: &str = "title";
pub(crate) const PREPROCESSING_DOWNLEVEL_MARKERS: &str = "downlevel_markers";
pub(crate) const PREPROCESSING_OFFICE_PARAGRAPH_TAGS: &str = "office_paragraph_tags";
pub(crate) const PREPROCESSING_INVISIBLE_PADDING: &str = "invisible_padding";

// `body.originals[].file`: the kept original body files (body ADR, decision 2). Each is shorter
// than `metadata.json` (13 units), which already sets the worst-case child reservation.

pub(crate) const BODY_HTML_NAME: &str = "body.html";
pub(crate) const BODY_RTF_NAME: &str = "body.rtf";
pub(crate) const BODY_TXT_NAME: &str = "body.txt";

// `body.originals[].note`.

pub(crate) const NOTE_AS_STORED: &str = "as_stored";
pub(crate) const NOTE_RECOVERED_FROM_RTF: &str = "recovered_from_rtf_charset_declaration_stale";

// `body.rtf_kind` (`rtf_deencap::RtfKind::label`).

pub(crate) const RTF_KIND_ENCAPSULATED_HTML: &str = "encapsulated_html";
pub(crate) const RTF_KIND_ENCAPSULATED_TEXT: &str = "encapsulated_text";
pub(crate) const RTF_KIND_PLAIN_RTF: &str = "plain_rtf";
pub(crate) const RTF_KIND_NOT_RTF: &str = "not_rtf";

// `body.loss[].reason` (`body::LossReason::label`).

pub(crate) const LOSS_TABLES_FLATTENED: &str = "tables_flattened";
pub(crate) const LOSS_RTF_NOT_CONVERTED: &str = "rtf_not_converted";
pub(crate) const LOSS_UNDECODABLE_BYTES_REPLACED: &str = "undecodable_bytes_replaced";
pub(crate) const LOSS_INVISIBLE_PADDING_REMOVED: &str = "invisible_padding_removed";
pub(crate) const LOSS_HTML_CONVERSION_FAILED: &str = "html_conversion_failed";
pub(crate) const LOSS_RTF_DECOMPRESSION_FAILED: &str = "rtf_decompression_failed";

// `envelope.recipients[].kind`.

pub(crate) const RECIPIENT_TO: &str = "to";
pub(crate) const RECIPIENT_CC: &str = "cc";
pub(crate) const RECIPIENT_BCC: &str = "bcc";

// The closed lists as arrays, in the registry's order, for a reader that validates an archive
// (`verify_archive.rs`). A test compares each with section 10 of the schema document.

pub(crate) const EXPORT_STATES: &[&str] = &[EXPORT_STATE_FINISHED, EXPORT_STATE_IN_PROGRESS];
pub(crate) const STATUSES: &[&str] = &[STATUS_COMPLETE, STATUS_PARTIAL, STATUS_FAILED];
pub(crate) const METADATA_KINDS: &[&str] = &[KIND_MESSAGE, KIND_EMBEDDED_MESSAGE];
pub(crate) const FOLDER_KINDS: &[&str] = &[KIND_FOLDER, KIND_ARCHIVE_ROOT];
pub(crate) const CHILD_KINDS: &[&str] = &[KIND_FOLDER, KIND_MESSAGE];
pub(crate) const SOURCE_KINDS: &[&str] = &[SOURCE_MSG_FILE, SOURCE_MSG_DIRECTORY, SOURCE_PST_FILE];
pub(crate) const HASH_SCOPES: &[&str] = &[HASH_SCOPE_FILE, HASH_SCOPE_MSG_LISTING];
pub(crate) const STATUS_REASONS: &[&str] = &[
    REASON_MESSAGE_UNREADABLE,
    REASON_DEPTH_CAPPED,
    REASON_RECIPIENTS_INCOMPLETE,
    REASON_ATTACHMENTS_NOT_EXTRACTED,
    REASON_BODY_FORM_UNREADABLE,
    REASON_FORMATTED_BODIES_NOT_CONVERTED,
];
pub(crate) const ATTACHMENT_STATUSES: &[&str] = &[
    ATTACHMENT_EXTRACTED,
    ATTACHMENT_NOT_EXTRACTED,
    ATTACHMENT_FAILED,
];
pub(crate) const ATTACHMENT_REASONS: &[&str] = &[
    ATTACHMENT_REASON_DATA_STREAM_MISSING,
    ATTACHMENT_REASON_DATA_READ_FAILED,
    ATTACHMENT_REASON_DATA_LENGTH_MISMATCH,
    ATTACHMENT_REASON_METHOD_NONE,
    ATTACHMENT_REASON_BY_REFERENCE,
    ATTACHMENT_REASON_OLE_OBJECT,
    ATTACHMENT_REASON_EMBEDDED_UNREADABLE,
    ATTACHMENT_REASON_EMBEDDED_UNSUPPORTED,
    REASON_DEPTH_CAPPED,
    ATTACHMENT_REASON_METHOD_UNRECOGNIZED,
    ATTACHMENT_REASON_METHOD_UNREADABLE,
];
pub(crate) const METHODS: &[&str] = &[
    METHOD_UNREADABLE,
    METHOD_NONE,
    METHOD_BY_VALUE,
    METHOD_BY_REFERENCE,
    METHOD_BY_REFERENCE_RESOLVE,
    METHOD_BY_REFERENCE_ONLY,
    METHOD_EMBEDDED_MESSAGE,
    METHOD_OLE,
    METHOD_UNRECOGNIZED,
];
pub(crate) const ADJUSTMENTS: &[&str] = &[
    ADJUSTMENT_RESERVED_CHAR_REPLACED,
    ADJUSTMENT_CONTROL_REMOVED,
    ADJUSTMENT_INVISIBLE_REMOVED,
    ADJUSTMENT_TRIMMED,
    ADJUSTMENT_DEVICE_NAME_MANGLED,
    ADJUSTMENT_TILDE_REPLACED,
    ADJUSTMENT_EMPTY_FALLBACK,
    ADJUSTMENT_TRUNCATED,
    ADJUSTMENT_SUFFIXED,
    ADJUSTMENT_DEPTH_CAPPED,
    ADJUSTMENT_SPECIAL_NAME_PROTECTED,
];
pub(crate) const BODY_SOURCES: &[&str] = &[
    BODY_SOURCE_NATIVE_HTML,
    BODY_SOURCE_RTF_HTML,
    BODY_SOURCE_PLAIN_TEXT,
    BODY_SOURCE_NONE,
];
pub(crate) const PREPROCESSING: &[&str] = &[
    PREPROCESSING_COMMENTS,
    PREPROCESSING_STYLE,
    PREPROCESSING_SCRIPT,
    PREPROCESSING_TITLE,
    PREPROCESSING_DOWNLEVEL_MARKERS,
    PREPROCESSING_OFFICE_PARAGRAPH_TAGS,
    PREPROCESSING_INVISIBLE_PADDING,
];
pub(crate) const ORIGINAL_FILES: &[&str] = &[BODY_HTML_NAME, BODY_RTF_NAME, BODY_TXT_NAME];
pub(crate) const ORIGINAL_NOTES: &[&str] = &[NOTE_AS_STORED, NOTE_RECOVERED_FROM_RTF];
pub(crate) const RTF_KINDS: &[&str] = &[
    RTF_KIND_ENCAPSULATED_HTML,
    RTF_KIND_ENCAPSULATED_TEXT,
    RTF_KIND_PLAIN_RTF,
    RTF_KIND_NOT_RTF,
];
pub(crate) const LOSS_REASONS: &[&str] = &[
    LOSS_TABLES_FLATTENED,
    LOSS_RTF_NOT_CONVERTED,
    LOSS_UNDECODABLE_BYTES_REPLACED,
    LOSS_INVISIBLE_PADDING_REMOVED,
    LOSS_HTML_CONVERSION_FAILED,
    LOSS_RTF_DECOMPRESSION_FAILED,
];
pub(crate) const RECIPIENT_KINDS: &[&str] = &[RECIPIENT_TO, RECIPIENT_CC, RECIPIENT_BCC];

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::archive::method_label;
    use crate::body::{Applied, BodySource, LossReason};
    use crate::naming::NameFlag;
    use crate::rtf_deencap::RtfKind;

    /// Values that are new at `1.0` and that no code emits yet, as (list, value). Each must still
    /// be in the registry. Remove an entry when the code starts to emit the value.
    const PENDING: &[(&str, &str)] = &[];

    /// The registry of the schema document: (list name, values in order).
    fn registry() -> BTreeMap<String, Vec<String>> {
        let text = include_str!("../docs/schema/archive-schema-1.md");
        let section = text
            .split("## 10. Registry of closed lists")
            .nth(1)
            .expect("section 10 is in the schema document")
            .split("## 11. Change rules")
            .next()
            .expect("section 11 follows section 10");
        let mut lists: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut current = String::new();
        for line in section.lines() {
            if let Some(name) = line
                .strip_prefix("### `")
                .and_then(|rest| rest.strip_suffix('`'))
            {
                current = name.to_string();
                lists.entry(current.clone()).or_default();
            } else if let Some(rest) = line.strip_prefix("- `") {
                let value = rest.split('`').next().unwrap_or_default();
                lists
                    .entry(current.clone())
                    .or_default()
                    .push(value.to_string());
            }
        }
        lists
    }

    /// The values the code can emit: (list name, labels).
    fn emitted() -> Vec<(&'static str, Vec<&'static str>)> {
        vec![
            (
                "root.export_state",
                vec![EXPORT_STATE_FINISHED, EXPORT_STATE_IN_PROGRESS],
            ),
            (
                "status",
                vec![STATUS_COMPLETE, STATUS_PARTIAL, STATUS_FAILED],
            ),
            ("metadata.kind", vec![KIND_MESSAGE, KIND_EMBEDDED_MESSAGE]),
            ("folder.kind", vec![KIND_FOLDER, KIND_ARCHIVE_ROOT]),
            ("children[].kind", vec![KIND_FOLDER, KIND_MESSAGE]),
            (
                "root.source.kind",
                vec![SOURCE_MSG_FILE, SOURCE_MSG_DIRECTORY, SOURCE_PST_FILE],
            ),
            (
                "root.source.sha256_scope",
                vec![HASH_SCOPE_FILE, HASH_SCOPE_MSG_LISTING],
            ),
            (
                "status_reasons[]",
                vec![
                    REASON_MESSAGE_UNREADABLE,
                    REASON_DEPTH_CAPPED,
                    REASON_RECIPIENTS_INCOMPLETE,
                    REASON_ATTACHMENTS_NOT_EXTRACTED,
                    REASON_BODY_FORM_UNREADABLE,
                    REASON_FORMATTED_BODIES_NOT_CONVERTED,
                ],
            ),
            (
                "attachments[].status",
                vec![
                    ATTACHMENT_EXTRACTED,
                    ATTACHMENT_NOT_EXTRACTED,
                    ATTACHMENT_FAILED,
                ],
            ),
            (
                "attachments[].reason",
                vec![
                    ATTACHMENT_REASON_DATA_STREAM_MISSING,
                    ATTACHMENT_REASON_DATA_READ_FAILED,
                    ATTACHMENT_REASON_DATA_LENGTH_MISMATCH,
                    ATTACHMENT_REASON_METHOD_NONE,
                    ATTACHMENT_REASON_BY_REFERENCE,
                    ATTACHMENT_REASON_OLE_OBJECT,
                    ATTACHMENT_REASON_EMBEDDED_UNREADABLE,
                    ATTACHMENT_REASON_EMBEDDED_UNSUPPORTED,
                    REASON_DEPTH_CAPPED,
                    ATTACHMENT_REASON_METHOD_UNRECOGNIZED,
                    ATTACHMENT_REASON_METHOD_UNREADABLE,
                ],
            ),
            (
                "root.scope.properties_not_preserved",
                SCOPE_PROPERTIES_NOT_PRESERVED.to_vec(),
            ),
            (
                "root.scope.items_not_exported",
                SCOPE_ITEMS_NOT_EXPORTED_PST.to_vec(),
            ),
            (
                "adjustments[]",
                [
                    NameFlag::ReservedCharReplaced,
                    NameFlag::ControlRemoved,
                    NameFlag::InvisibleRemoved,
                    NameFlag::Trimmed,
                    NameFlag::DeviceNameMangled,
                    NameFlag::TildeReplaced,
                    NameFlag::EmptyFallback,
                    NameFlag::Truncated,
                    NameFlag::Suffixed,
                    NameFlag::DepthCapped,
                    NameFlag::SpecialNameProtected,
                ]
                .iter()
                .map(|flag| flag.label())
                .collect(),
            ),
            (
                "body.source",
                [
                    BodySource::NativeHtml,
                    BodySource::RtfHtml,
                    BodySource::PlainText,
                    BodySource::None,
                ]
                .iter()
                .map(|source| source.label())
                .collect(),
            ),
            (
                "body.loss[].reason",
                LossReason::ALL
                    .iter()
                    .map(|reason| reason.label())
                    .collect(),
            ),
            (
                "body.rtf_kind",
                [
                    RtfKind::EncapsulatedHtml,
                    RtfKind::EncapsulatedText,
                    RtfKind::PlainRtf,
                    RtfKind::NotRtf,
                ]
                .iter()
                .map(|kind| kind.label())
                .collect(),
            ),
            (
                "attachments[].method",
                // Through the production mapping: absent, every known value, and an unknown one.
                [None]
                    .into_iter()
                    .chain((0..=7).map(Some))
                    .map(method_label)
                    .collect(),
            ),
            (
                "body.preprocessing[]",
                Applied {
                    comments: true,
                    style: true,
                    script: true,
                    title: true,
                    downlevel_markers: true,
                    office_paragraph_tags: true,
                }
                .labels(true),
            ),
            (
                "body.originals[].file",
                vec![BODY_HTML_NAME, BODY_RTF_NAME, BODY_TXT_NAME],
            ),
            (
                "body.originals[].note",
                vec![NOTE_AS_STORED, NOTE_RECOVERED_FROM_RTF],
            ),
            (
                "envelope.recipients[].kind",
                vec![RECIPIENT_TO, RECIPIENT_CC, RECIPIENT_BCC],
            ),
        ]
    }

    #[test]
    fn every_registry_list_is_covered() {
        let covered: Vec<&str> = emitted().iter().map(|(list, _)| *list).collect();
        for list in registry().keys() {
            assert!(
                covered.contains(&list.as_str()),
                "the registry list `{list}` is not compared with the code"
            );
        }
    }

    #[test]
    fn every_label_the_code_emits_is_in_the_registry() {
        let registry = registry();
        for (list, labels) in emitted() {
            let values = registry
                .get(list)
                .unwrap_or_else(|| panic!("the registry has no list `{list}`"));
            for label in labels {
                assert!(
                    values.iter().any(|value| value == label),
                    "`{label}` is emitted for `{list}` but is not in the registry"
                );
            }
        }
    }

    #[test]
    fn every_registry_value_is_emitted_or_pending() {
        let registry = registry();
        for (list, labels) in emitted() {
            for value in &registry[list] {
                let pending = PENDING.contains(&(list, value.as_str()));
                let emitted = labels.contains(&value.as_str());
                assert!(
                    emitted || pending,
                    "`{value}` is in the registry list `{list}` but is neither emitted nor pending"
                );
                assert!(
                    !(emitted && pending),
                    "`{value}` in `{list}` is emitted now: remove it from PENDING"
                );
            }
        }
    }

    #[test]
    fn pending_values_are_in_the_registry() {
        let registry = registry();
        for (list, value) in PENDING {
            let values = registry
                .get(*list)
                .unwrap_or_else(|| panic!("the registry has no list `{list}`"));
            assert!(
                values.iter().any(|v| v == value),
                "PENDING names `{value}` for `{list}`, which the registry does not list"
            );
        }
    }

    #[test]
    fn the_list_arrays_equal_the_registry_in_order() {
        let registry = registry();
        let arrays: Vec<(&str, &[&str])> = vec![
            ("root.export_state", EXPORT_STATES),
            ("status", STATUSES),
            ("metadata.kind", METADATA_KINDS),
            ("folder.kind", FOLDER_KINDS),
            ("children[].kind", CHILD_KINDS),
            ("root.source.kind", SOURCE_KINDS),
            ("root.source.sha256_scope", HASH_SCOPES),
            ("status_reasons[]", STATUS_REASONS),
            ("attachments[].status", ATTACHMENT_STATUSES),
            ("attachments[].reason", ATTACHMENT_REASONS),
            ("attachments[].method", METHODS),
            ("adjustments[]", ADJUSTMENTS),
            ("body.source", BODY_SOURCES),
            ("body.preprocessing[]", PREPROCESSING),
            ("body.originals[].file", ORIGINAL_FILES),
            ("body.originals[].note", ORIGINAL_NOTES),
            ("body.rtf_kind", RTF_KINDS),
            ("body.loss[].reason", LOSS_REASONS),
            ("envelope.recipients[].kind", RECIPIENT_KINDS),
        ];
        for (list, values) in arrays {
            let expected: Vec<&str> = registry[list].iter().map(String::as_str).collect();
            assert_eq!(values, expected.as_slice(), "the array for `{list}`");
        }
    }
}
