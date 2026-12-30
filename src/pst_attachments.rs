//! The concrete route from a PST message to its attachments' payloads (M4i step 0).
//!
//! `outlook-pst` 1.2.0's dyn `Store` and `Message` API cannot reach an attachment. The concrete
//! Unicode types can: `UnicodeMessage::read`, then `UnicodeAttachment::read` with the node ID
//! taken from the attachment-table row ID, then `data()`. Everything that touches that route,
//! and the table plumbing around it, lives here apart from the exporter that uses it.
//!
//! Unicode PSTs only. An ANSI store needs a parallel path (`AnsiAttachment`) and has no fixture.
//! Nothing here prints; error labels carry a variant name and never a payload, so they are safe
//! to count.

use std::io;
use std::path::Path;
use std::rc::Rc;

use anyhow::Result;
use outlook_pst::ltp::table_context::TableContext;
use outlook_pst::messaging::attachment::UnicodeAttachment;
use outlook_pst::messaging::message::{Message as PstMessage, UnicodeMessage};
use outlook_pst::ndb::node_id::NodeId;
use outlook_pst::{AnsiPstFile, UnicodePstFile};

use crate::pst::{column_index, read_i32_at};
use crate::pst_text::{TextReader, read_text_at};
use crate::shared::{PROP_ATTACH_CONTENT_ID, PROP_ATTACH_METHOD, contained, run_contained};

/// One row of a message's attachment table, as far as it could be read.
pub(crate) struct AttachmentRow {
    /// The row ID, which the crate takes as the attachment's sub-node ID.
    pub(crate) node: NodeId,
    /// `PidTagAttachMethod` from the row, when present and a 32-bit integer.
    pub(crate) method: Option<i32>,
    /// `PidTagAttachContentId` from the row, when the table has that column and the value is
    /// not blank.
    pub(crate) content_id: Option<String>,
    /// True when the table has a content-ID column at all. When it does not, the content ID can
    /// only be read from the attachment itself.
    pub(crate) content_id_column: bool,
}

/// The attachment-table rows of `message`, in table order, or `None` when the message has no
/// attachment table. Text columns are read through `text`, under the code page it holds.
pub(crate) fn attachment_rows(
    message: &dyn PstMessage,
    text: &mut TextReader,
) -> Option<Vec<AttachmentRow>> {
    let table_rc = message.attachment_table()?;
    let table: &dyn TableContext = table_rc.as_ref();
    let context = table.context();
    let method_idx = column_index(context, PROP_ATTACH_METHOD);
    let content_idx = column_index(context, PROP_ATTACH_CONTENT_ID);

    Some(
        table
            .rows_matrix()
            .map(|row| {
                let node = NodeId::from(u32::from(row.id()));
                match row.columns(context) {
                    Ok(values) => AttachmentRow {
                        node,
                        method: method_idx.and_then(|i| read_i32_at(table, context, &values, i)),
                        content_id: content_idx
                            .and_then(|i| read_text_at(table, context, &values, i, text))
                            .filter(|id| !id.trim().is_empty()),
                        content_id_column: content_idx.is_some(),
                    },
                    Err(_) => AttachmentRow {
                        node,
                        method: None,
                        content_id: None,
                        content_id_column: content_idx.is_some(),
                    },
                }
            })
            .collect(),
    )
}

/// Opens one attachment of a concrete Unicode message. This reads every property of the
/// attachment, the payload included (the crate ignores the property filter for attachments), so
/// a by-value payload is held in memory about twice while the returned object lives.
pub(crate) fn open_attachment(
    message: &Rc<UnicodeMessage>,
    node: NodeId,
) -> io::Result<Rc<UnicodeAttachment>> {
    UnicodeAttachment::read(Rc::clone(message), node, None)
}

/// An ANSI-format PST (Outlook 97-2002) that `tsp` declines to export: only Unicode PSTs are read
/// by the export. A typed error so that `main` gives it exit status 2, the status of any refusal
/// (`EXIT_REFUSED`: understood the input, wrote nothing, the caller can act); every other open
/// failure stays a plain error (1). It carries no file name or path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct AnsiPstRefusal;

impl std::fmt::Display for AnsiPstRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "ANSI-format PST: only Unicode PSTs can be exported; nothing was written"
        )
    }
}

impl std::error::Error for AnsiPstRefusal {}

/// Opens `path` as a Unicode PST. An ANSI-format PST is told apart from an unreadable file and
/// refused with [`AnsiPstRefusal`] (exit status 2).
pub(crate) fn open_unicode_pst(path: &Path) -> Result<UnicodePstFile> {
    match contained(|| UnicodePstFile::open(path), "opening the PST")? {
        Ok(pst) => Ok(pst),
        Err(err) => {
            if run_contained(|| AnsiPstFile::open(path).is_ok()).unwrap_or(false) {
                return Err(anyhow::Error::new(AnsiPstRefusal));
            }
            Err(anyhow::Error::new(err).context("failed to open PST"))
        }
    }
}

/// True when the reader refused a by-value attachment only because its data is empty. A
/// variable-length property with heap id 0 holds no bytes (MS-PST), `outlook-pst` returns it
/// as a null value, and its by-value arm accepts binary data only. Classic Outlook saves such
/// an attachment as a file of 0 bytes. The row's method is checked because the crate raises
/// the same label for other methods.
pub(crate) fn is_empty_by_value(label: &str, method: Option<i32>) -> bool {
    method == Some(crate::shared::ATTACH_METHOD_BY_VALUE)
        && label == "InvalidMessageObjectData(Null)"
}

/// True for the error labels that mean the attachment has no data to read: its data property is
/// null (an empty value) or missing. Any other label is a read failure.
pub(crate) fn is_missing_data_label(label: &str) -> bool {
    label == "InvalidMessageObjectData(Null)" || label == "AttachmentMessageObjectDataNotFound"
}

/// A content-free label for a read error: the name of the crate's error variant, followed by its
/// payload only when that payload is one bare word or number (a property type such as `Null`, a
/// method number), or the kind of a plain I/O error. A quoted, braced, or multi-part payload is
/// never kept, so no text from a file can reach a label. The crate raises some variants whose
/// names do not match the failing arm (the by-value arm uses the embedded-message variants), so
/// a label is only meaningful beside the attachment method.
pub(crate) fn error_label(err: &io::Error) -> String {
    match err.get_ref() {
        Some(inner) => debug_label(&format!("{inner:?}")),
        None => format!("io_{:?}", err.kind()),
    }
}

/// `Name`, or `Name(payload)` when the `Debug` text is exactly `Name(payload)` and the payload is
/// one bare word or number. `unnamed` when the text does not start with a name (a boxed text
/// error starts with a quote, so its text is never kept).
fn debug_label(text: &str) -> String {
    let name = leading_identifier(text);
    if name.is_empty() {
        return "unnamed".to_string();
    }
    let payload = text[name.len()..]
        .strip_prefix('(')
        .and_then(|rest| rest.strip_suffix(')'));
    match payload {
        Some(word)
            if !word.is_empty()
                && word
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') =>
        {
            format!("{name}({word})")
        }
        _ => name.to_string(),
    }
}

/// The leading run of ASCII letters, digits, and underscores of `text` (possibly empty).
fn leading_identifier(text: &str) -> &str {
    let end = text
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .unwrap_or(text.len());
    &text[..end]
}

#[cfg(test)]
mod tests {
    use std::fmt;

    use super::*;

    #[derive(Debug)]
    enum Kind {
        Null,
    }

    #[derive(Debug)]
    #[allow(dead_code)]
    enum FakeError {
        Empty,
        MissingThing(u32),
        Typed(Kind),
        Named(String),
        Located { index: u32 },
    }

    impl fmt::Display for FakeError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(f, "fake")
        }
    }

    impl std::error::Error for FakeError {}

    fn label_of(error: FakeError) -> String {
        error_label(&io::Error::new(io::ErrorKind::InvalidData, error))
    }

    #[test]
    fn a_bare_word_or_number_payload_is_kept() {
        assert_eq!(label_of(FakeError::Typed(Kind::Null)), "Typed(Null)");
        assert_eq!(label_of(FakeError::MissingThing(7)), "MissingThing(7)");
        assert_eq!(label_of(FakeError::Empty), "Empty");
    }

    #[test]
    fn a_text_or_structured_payload_is_never_kept() {
        assert_eq!(
            label_of(FakeError::Named("secret subject line".to_string())),
            "Named"
        );
        assert_eq!(label_of(FakeError::Located { index: 3 }), "Located");
    }

    #[test]
    fn a_boxed_text_error_is_never_kept() {
        let err = io::Error::new(io::ErrorKind::InvalidData, "secret subject line");
        assert_eq!(error_label(&err), "unnamed");
    }

    #[test]
    fn only_a_null_or_missing_data_property_counts_as_missing_data() {
        assert!(is_missing_data_label("InvalidMessageObjectData(Null)"));
        assert!(is_missing_data_label("AttachmentMessageObjectDataNotFound"));
        assert!(!is_missing_data_label("InvalidMessageObjectData(Binary)"));
        assert!(!is_missing_data_label("AttachmentMethodNotFound"));
        assert!(!is_missing_data_label("io_UnexpectedEof"));
    }

    #[test]
    fn only_a_null_by_value_attachment_is_an_empty_file() {
        let by_value = Some(crate::shared::ATTACH_METHOD_BY_VALUE);
        let null = "InvalidMessageObjectData(Null)";
        assert!(is_empty_by_value(null, by_value));
        assert!(!is_empty_by_value(null, None));
        assert!(!is_empty_by_value(null, Some(5)));
        assert!(!is_empty_by_value(
            "AttachmentMessageObjectDataNotFound",
            by_value
        ));
        assert!(!is_empty_by_value(
            "InvalidMessageObjectData(Binary)",
            by_value
        ));
    }

    #[test]
    fn a_plain_io_error_is_labelled_by_its_kind() {
        let err = io::Error::from(io::ErrorKind::UnexpectedEof);
        assert_eq!(error_label(&err), "io_UnexpectedEof");
    }

    #[test]
    fn the_debug_label_keeps_only_a_name_and_one_bare_payload() {
        let cases = [
            ("Name", "Name"),
            ("Name(Null)", "Name(Null)"),
            ("Name(3)", "Name(3)"),
            ("Name(-1)", "Name(-1)"),
            ("Name()", "Name"),
            ("Name(12, \"x\")", "Name"),
            ("Name(\"x\")", "Name"),
            ("Name { a: 1 }", "Name"),
            ("Name(Null) tail", "Name"),
            ("Name(a b)", "Name"),
            ("\"quoted\"", "unnamed"),
            ("", "unnamed"),
        ];
        for (text, label) in cases {
            assert_eq!(debug_label(text), label, "text {text:?}");
        }
    }
}
