//! The strict content hash of a message (`content_sha256`, scheme `tsp-content-1`).
//!
//! The preimage is a compact JSON document built only from what the message's own
//! `metadata.json` records, so the hash can be recomputed from the archive alone
//! (`tools/check_content_hash_study.py --verify`). Section 9 of
//! `docs/schema/archive-schema-1.md` is normative. The field order of the structs below is the
//! serialization order, so it is part of the scheme: changing it needs a new major version.

use serde::Serialize;

use crate::archive::{
    AddressRecord, AttachmentRecord, EnvelopeRecord, MessageMetadata, OriginalRecord,
    RecipientRecord, sha256_hex,
};
use crate::vocab::{BODY_HTML_NAME, BODY_RTF_NAME, BODY_TXT_NAME, NOTE_RECOVERED_FROM_RTF};

const SCHEME: &str = "tsp-content-1";

#[derive(Serialize)]
struct Preimage<'a> {
    scheme: &'static str,
    subject: Option<&'a str>,
    internet_message_id: Option<&'a str>,
    envelope: Envelope<'a>,
    internet_codepage: Option<u32>,
    body_forms: Vec<BodyForm<'a>>,
    attachments: Vec<Attachment<'a>>,
}

/// The recorded envelope without `date_utc`, which is derived.
#[derive(Serialize)]
struct Envelope<'a> {
    sender: Option<&'a AddressRecord>,
    sent_representing: Option<&'a AddressRecord>,
    recipients: &'a [RecipientRecord],
    recipients_unlisted: usize,
    submit_time_filetime: Option<i64>,
    delivery_time_filetime: Option<i64>,
    importance: Option<i32>,
    sensitivity: Option<i32>,
    conversation_topic: Option<&'a str>,
    conversation_index_hex: Option<&'a str>,
    transport_headers: Option<&'a str>,
}

#[derive(Serialize)]
struct BodyForm<'a> {
    file: &'a str,
    bytes: u64,
    sha256: &'a str,
}

#[derive(Serialize)]
struct Attachment<'a> {
    name: &'a str,
    method_code: Option<i32>,
    content_id: Option<&'a str>,
    status: &'a str,
    bytes: Option<u64>,
    sha256: Option<&'a str>,
    message_content_sha256: Option<&'a str>,
}

/// The hash of `meta`, or `None` when the message was not read (`body`, `envelope`, or
/// `attachments` is null: a failed record, or one at the nesting cap).
pub(crate) fn content_sha256(meta: &MessageMetadata) -> Option<String> {
    let (Some(body), Some(envelope), Some(attachments)) =
        (&meta.body, &meta.envelope, &meta.attachments)
    else {
        return None;
    };
    // Serializing structs of strings and integers into a `String` cannot fail.
    let preimage = preimage(
        meta.subject.as_deref(),
        meta.internet_message_id.as_deref(),
        envelope,
        body.internet_codepage,
        &body.originals,
        attachments,
    )
    .ok()?;
    Some(sha256_hex(preimage.as_bytes()))
}

fn preimage(
    subject: Option<&str>,
    internet_message_id: Option<&str>,
    envelope: &EnvelopeRecord,
    internet_codepage: Option<u32>,
    originals: &[OriginalRecord],
    attachments: &[AttachmentRecord],
) -> serde_json::Result<String> {
    // HTML recovered from the RTF is derived by this tool, not a source form. Plain text is an
    // alternative rendering of an HTML or RTF original: it counts only when it is the sole one.
    let source_forms = || {
        originals
            .iter()
            .filter(|o| o.note != Some(NOTE_RECOVERED_FROM_RTF))
    };
    let formatted = source_forms().any(|o| o.file == BODY_HTML_NAME || o.file == BODY_RTF_NAME);
    let body_forms = source_forms()
        .filter(|o| !(formatted && o.file == BODY_TXT_NAME))
        .map(|o| BodyForm {
            file: o.file,
            bytes: o.bytes,
            sha256: &o.sha256,
        })
        .collect();
    serde_json::to_string(&Preimage {
        scheme: SCHEME,
        subject,
        internet_message_id,
        envelope: Envelope {
            sender: envelope.sender.as_ref(),
            sent_representing: envelope.sent_representing.as_ref(),
            recipients: &envelope.recipients,
            recipients_unlisted: envelope.recipients_unlisted,
            submit_time_filetime: envelope.submit_time_filetime,
            delivery_time_filetime: envelope.delivery_time_filetime,
            importance: envelope.importance,
            sensitivity: envelope.sensitivity,
            conversation_topic: envelope.conversation_topic.as_deref(),
            conversation_index_hex: envelope.conversation_index_hex.as_deref(),
            transport_headers: envelope.transport_headers.as_deref(),
        },
        internet_codepage,
        body_forms,
        attachments: attachments
            .iter()
            .map(|a| Attachment {
                name: &a.name.original,
                method_code: a.method_code,
                content_id: a.content_id.as_deref(),
                status: a.status,
                bytes: a.bytes,
                sha256: a.sha256.as_deref(),
                message_content_sha256: a.message_content_sha256.as_deref(),
            })
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::archive::NameRecord;
    use crate::vocab::{
        ATTACHMENT_EXTRACTED, ATTACHMENT_NOT_EXTRACTED, METHOD_BY_VALUE, METHOD_OLE,
        NOTE_AS_STORED, RECIPIENT_TO,
    };

    /// The value `tools/check_content_hash_study.py --test-vector` prints (schema, section 9).
    const VECTOR: &str = "c0cc821745850dbbfca307a22631a7d1f6504b9928b181ccd53c51071a379c31";

    fn original(
        file: &'static str,
        bytes: u64,
        pair: &str,
        note: Option<&'static str>,
    ) -> OriginalRecord {
        OriginalRecord {
            file,
            bytes,
            sha256: pair.repeat(32),
            note,
        }
    }

    fn vector_attachments() -> Vec<AttachmentRecord> {
        let pdf = AttachmentRecord {
            name: NameRecord {
                original: "a.pdf".to_string(),
                adjustments: Vec::new(),
            },
            method: METHOD_BY_VALUE,
            method_code: Some(1),
            content_id: None,
            inline: false,
            status: ATTACHMENT_EXTRACTED,
            reason: None,
            file: None,
            bytes: Some(5),
            sha256: Some("01".repeat(32)),
            message_content_sha256: None,
        };
        let ole = AttachmentRecord {
            name: NameRecord {
                original: String::new(),
                adjustments: Vec::new(),
            },
            method: METHOD_OLE,
            method_code: Some(6),
            status: ATTACHMENT_NOT_EXTRACTED,
            bytes: None,
            sha256: None,
            ..pdf.clone()
        };
        vec![pdf, ole]
    }

    fn vector_hash(attachments: &[AttachmentRecord]) -> String {
        let envelope = EnvelopeRecord {
            sender: Some(AddressRecord {
                display_name: Some("A".to_string()),
                address_type: Some("SMTP".to_string()),
                email_address: Some("a@example.com".to_string()),
                smtp_address: Some("a@example.com".to_string()),
            }),
            sent_representing: None,
            recipients: vec![RecipientRecord {
                kind: RECIPIENT_TO,
                address: AddressRecord {
                    display_name: None,
                    address_type: Some("EX".to_string()),
                    email_address: Some("/O=EX/CN=B".to_string()),
                    smtp_address: None,
                },
            }],
            recipients_unlisted: 0,
            submit_time_filetime: Some(133_000_000_000_000_000),
            delivery_time_filetime: None,
            date_utc: None,
            importance: Some(1),
            sensitivity: None,
            conversation_topic: Some("t".to_string()),
            conversation_index_hex: Some("01abcd".to_string()),
            transport_headers: Some("Received: x\r\nSubject: y".to_string()),
        };
        let originals = [
            original(BODY_HTML_NAME, 3, "ab", Some(NOTE_AS_STORED)),
            original(BODY_HTML_NAME, 9, "cd", Some(NOTE_RECOVERED_FROM_RTF)),
            original(BODY_TXT_NAME, 2, "ef", None),
        ];
        let text = preimage(
            Some("Quote \" backslash \\ unit\u{1f} del\u{7f} line\u{2028}sep \u{1F600} caf\u{e9}"),
            Some("<id@example.com>"),
            &envelope,
            Some(65001),
            &originals,
            attachments,
        )
        .expect("preimage");
        sha256_hex(text.as_bytes())
    }

    #[test]
    fn the_hash_reproduces_the_study_scripts_test_vector() {
        assert_eq!(vector_hash(&vector_attachments()), VECTOR);
    }

    #[test]
    fn an_embedded_messages_hash_is_part_of_its_parents() {
        let mut attachments = vector_attachments();
        attachments[0].message_content_sha256 = Some("02".repeat(32));
        assert_ne!(vector_hash(&attachments), VECTOR);
    }
}
