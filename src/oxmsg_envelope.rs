//! Envelope extraction (M4d) from the custom MS-OXMSG layer: sender, sent-representing, To / Cc /
//! Bcc recipients, submit and delivery times, importance, sensitivity, the transport headers, and
//! the conversation fields. Reads real content into memory and returns it as model types; prints
//! nothing.
//!
//! The property identifiers, the grouping of an address's four properties, and the rule that
//! turns a stored recipient type into To, Cc, or Bcc are shared with the PST reader and live in
//! `envelope_props.rs` (since drop B). Their confirmation status is listed in
//! `docs/plans/m4d-envelope-properties.md`.

use std::path::{Path, PathBuf};

use crate::dry_run::{PROP_DELIVERY_TIME, PROP_SUBMIT_TIME};
use crate::envelope_props::{
    AddressProps, PROP_CONVERSATION_INDEX, PROP_CONVERSATION_TOPIC, PROP_IMPORTANCE,
    PROP_SENSITIVITY, PROP_TRANSPORT_HEADERS, RECIPIENT_PROPS, SENDER_PROPS,
    SENT_REPRESENTING_PROPS, recipient_kind,
};
use crate::model::{Address, Envelope, Recipient};
use crate::oxmsg_classify::{
    OxmsgEntryKind, OxmsgEntryScope, cfb_entry_name, classify_oxmsg_entry, top_level_storage_paths,
};
use crate::oxmsg_decode::{
    DecodedFixedValue, decode_fixed_value, decode_properties_stream, extract_string8_codepage,
    properties_stream_header_len, read_stream_bytes,
};
use crate::oxmsg_extract::read_string_property;
use crate::shared::{CompoundFile, PROP_RECIPIENT_TYPE};

const PT_BINARY: u16 = 0x0102;
const PT_LONG: u16 = 0x0003;
const PT_SYSTIME: u16 = 0x0040;

/// A string property, or `None` when absent or empty.
fn read_text(comp: &mut CompoundFile, base: &Path, id: u16, codepage: u32) -> Option<String> {
    read_string_property(comp, base, id, codepage).filter(|s| !s.is_empty())
}

/// An address read from the properties under `base`; `None` when none of the four is present.
fn read_address(
    comp: &mut CompoundFile,
    base: &Path,
    codepage: u32,
    props: &AddressProps,
) -> Option<Address> {
    let address = Address {
        display_name: read_text(comp, base, props.name, codepage),
        address_type: read_text(comp, base, props.address_type, codepage),
        email_address: read_text(comp, base, props.email_address, codepage),
        smtp_address: read_text(comp, base, props.smtp_address, codepage),
    };
    if address.is_empty() {
        None
    } else {
        Some(address)
    }
}

/// The fixed-size message properties the envelope needs, read from the properties stream.
struct FixedValues {
    submit_time: Option<i64>,
    delivery_time: Option<i64>,
    importance: Option<i32>,
    sensitivity: Option<i32>,
}

fn read_fixed_values(comp: &mut CompoundFile, base: &Path, header_len: usize) -> FixedValues {
    let mut out = FixedValues {
        submit_time: None,
        delivery_time: None,
        importance: None,
        sensitivity: None,
    };
    let Some(bytes) = read_stream_bytes(comp, &base.join("__properties_version1.0")) else {
        return out;
    };
    let Some(decoded) = decode_properties_stream(&bytes, header_len) else {
        return out;
    };
    for entry in &decoded.entries {
        match (entry.property_id, entry.property_type) {
            (PROP_SUBMIT_TIME, PT_SYSTIME) | (PROP_DELIVERY_TIME, PT_SYSTIME) => {
                if let Some(DecodedFixedValue::SysTime(ticks)) =
                    decode_fixed_value(entry.property_type, &entry.tail)
                {
                    let ticks = i64::try_from(ticks).ok();
                    if entry.property_id == PROP_SUBMIT_TIME {
                        out.submit_time = ticks;
                    } else {
                        out.delivery_time = ticks;
                    }
                }
            }
            (PROP_IMPORTANCE, PT_LONG) => {
                if let Some(DecodedFixedValue::Long(v)) =
                    decode_fixed_value(entry.property_type, &entry.tail)
                {
                    out.importance = Some(v);
                }
            }
            (PROP_SENSITIVITY, PT_LONG) => {
                if let Some(DecodedFixedValue::Long(v)) =
                    decode_fixed_value(entry.property_type, &entry.tail)
                {
                    out.sensitivity = Some(v);
                }
            }
            _ => {}
        }
    }
    out
}

/// The recipient type (`PidTagRecipientType`) of one recipient storage, as stored (with any
/// optional flags still set).
fn read_recipient_type(comp: &mut CompoundFile, recipient_path: &Path) -> Option<i32> {
    let bytes = read_stream_bytes(comp, &recipient_path.join("__properties_version1.0"))?;
    let decoded = decode_properties_stream(&bytes, 8)?;
    decoded.entries.iter().find_map(|entry| {
        if entry.property_id != PROP_RECIPIENT_TYPE || entry.property_type != PT_LONG {
            return None;
        }
        match decode_fixed_value(entry.property_type, &entry.tail) {
            Some(DecodedFixedValue::Long(v)) => Some(v),
            _ => None,
        }
    })
}

/// To, Cc, and Bcc recipients in storage order, plus the number of storages that are none of
/// those (the originator row, an unknown type, or an unreadable type), and whether any type was
/// unreadable (the list may then be short). The optional MAPI_P1 and
/// MAPI_SUBMITTED flags are ignored when classifying (`envelope_props::recipient_kind`).
fn read_recipients(
    comp: &mut CompoundFile,
    base: &Path,
    codepage: u32,
) -> (Vec<Recipient>, usize, bool) {
    let mut paths: Vec<PathBuf> = if base == Path::new("/") {
        top_level_storage_paths(&*comp, OxmsgEntryKind::RecipientStorage)
            .into_iter()
            .collect()
    } else {
        recipient_storage_paths_under(&*comp, base)
    };
    paths.sort();

    let mut recipients = Vec::new();
    let mut unlisted = 0usize;
    let mut incomplete = false;
    for path in paths {
        let stored = read_recipient_type(comp, &path);
        let Some(kind) = stored.and_then(recipient_kind) else {
            incomplete |= stored.is_none();
            unlisted += 1;
            continue;
        };
        let address = read_address(comp, &path, codepage, &RECIPIENT_PROPS).unwrap_or_default();
        recipients.push(Recipient { kind, address });
    }
    (recipients, unlisted, incomplete)
}

/// The recipient storages directly under `base`: those of a nested message (M4f-2a).
fn recipient_storage_paths_under(comp: &CompoundFile, base: &Path) -> Vec<PathBuf> {
    comp.walk()
        .filter(|e| {
            e.path().parent() == Some(base)
                && matches!(
                    classify_oxmsg_entry(&cfb_entry_name(e.path()), e.is_root()),
                    OxmsgEntryKind::RecipientStorage
                )
        })
        .map(|e| e.path().to_path_buf())
        .collect()
}

/// Reads the envelope of the message whose own streams live at the root of `comp`.
#[allow(dead_code)]
pub(crate) fn extract_envelope(comp: &mut CompoundFile) -> Envelope {
    let header_len = properties_stream_header_len(OxmsgEntryScope::Message).unwrap_or(32);
    extract_envelope_at(comp, Path::new("/"), header_len)
}

/// [`extract_envelope`] for the message whose own streams live directly under `base` (an
/// embedded-object storage for a nested message, M4f-2a). `header_len` is the header length of
/// that message's properties stream: 32 for the file's message, 24 for an embedded one.
pub(crate) fn extract_envelope_at(
    comp: &mut CompoundFile,
    base: &Path,
    header_len: usize,
) -> Envelope {
    let codepage = extract_string8_codepage(comp, base, header_len).codepage;

    let fixed = read_fixed_values(comp, base, header_len);
    let (recipients, recipients_unlisted, recipients_incomplete) =
        read_recipients(comp, base, codepage);
    let conversation_index = read_stream_bytes(
        comp,
        &base.join(format!(
            "__substg1.0_{PROP_CONVERSATION_INDEX:04X}{PT_BINARY:04X}"
        )),
    )
    .filter(|bytes| !bytes.is_empty());

    Envelope {
        sender: read_address(comp, base, codepage, &SENDER_PROPS),
        sent_representing: read_address(comp, base, codepage, &SENT_REPRESENTING_PROPS),
        recipients,
        recipients_unlisted,
        recipients_incomplete,
        submit_time: fixed.submit_time,
        delivery_time: fixed.delivery_time,
        importance: fixed.importance,
        sensitivity: fixed.sensitivity,
        conversation_topic: read_text(comp, base, PROP_CONVERSATION_TOPIC, codepage),
        conversation_index,
        transport_headers: read_text(comp, base, PROP_TRANSPORT_HEADERS, codepage),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::envelope_props::{
        PROP_RECIPIENT_ADDRESS_TYPE, PROP_RECIPIENT_DISPLAY_NAME, PROP_RECIPIENT_EMAIL_ADDRESS,
        PROP_RECIPIENT_SMTP_ADDRESS, PROP_SENDER_ADDRESS_TYPE, PROP_SENDER_EMAIL_ADDRESS,
        PROP_SENDER_NAME, PROP_SENDER_SMTP_ADDRESS, PROP_SENT_REPRESENTING_NAME,
    };
    use crate::model::RecipientKind;
    use std::io::Write;

    fn entry(ty: u16, id: u16, value: [u8; 8]) -> Vec<u8> {
        let mut v = Vec::new();
        v.extend_from_slice(&ty.to_le_bytes());
        v.extend_from_slice(&id.to_le_bytes());
        v.extend_from_slice(&6u32.to_le_bytes());
        v.extend_from_slice(&value);
        v
    }

    fn long_entry(id: u16, value: i32) -> Vec<u8> {
        let mut bytes = [0u8; 8];
        bytes[..4].copy_from_slice(&value.to_le_bytes());
        entry(PT_LONG, id, bytes)
    }

    fn utf16(s: &str) -> Vec<u8> {
        s.encode_utf16().flat_map(|u| u.to_le_bytes()).collect()
    }

    fn put(comp: &mut cfb::CompoundFile<std::fs::File>, path: &str, bytes: &[u8]) {
        let mut stream = comp.create_stream(path).expect("create stream");
        stream.write_all(bytes).expect("write stream");
        stream.flush().expect("flush stream");
    }

    fn put_text(comp: &mut cfb::CompoundFile<std::fs::File>, base: &str, id: u16, text: &str) {
        put(
            comp,
            &format!("{base}/__substg1.0_{id:04X}001F"),
            &utf16(text),
        );
    }

    fn add_recipient(
        comp: &mut cfb::CompoundFile<std::fs::File>,
        index: u32,
        recipient_type: Option<i32>,
        name: &str,
        address_type: Option<&str>,
        email: Option<&str>,
        smtp: Option<&str>,
    ) {
        let base = format!("/__recip_version1.0_#{index:08X}");
        comp.create_storage(&base)
            .expect("create recipient storage");
        let mut props = vec![0u8; 8];
        if let Some(t) = recipient_type {
            props.extend(long_entry(PROP_RECIPIENT_TYPE, t));
        }
        put(comp, &format!("{base}/__properties_version1.0"), &props);
        put_text(comp, &base, PROP_RECIPIENT_DISPLAY_NAME, name);
        if let Some(v) = address_type {
            put_text(comp, &base, PROP_RECIPIENT_ADDRESS_TYPE, v);
        }
        if let Some(v) = email {
            put_text(comp, &base, PROP_RECIPIENT_EMAIL_ADDRESS, v);
        }
        if let Some(v) = smtp {
            put_text(comp, &base, PROP_RECIPIENT_SMTP_ADDRESS, v);
        }
    }

    fn temp_file(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("tsp-env-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp dir");
        dir.join("m.msg")
    }

    #[test]
    fn a_message_with_nothing_has_an_empty_envelope() {
        let path = temp_file("empty");
        let mut comp = cfb::create(&path).expect("create CFB");
        put(&mut comp, "/__properties_version1.0", &[0u8; 32]);
        drop(comp);
        let mut comp = cfb::open(&path).expect("open CFB");
        assert_eq!(extract_envelope(&mut comp), Envelope::default());
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn a_full_envelope_is_read() {
        let path = temp_file("full");
        let mut comp = cfb::create(&path).expect("create CFB");

        let mut props = vec![0u8; 32];
        props.extend(entry(
            PT_SYSTIME,
            PROP_SUBMIT_TIME,
            133_000_000_000_000_000u64.to_le_bytes(),
        ));
        props.extend(entry(
            PT_SYSTIME,
            PROP_DELIVERY_TIME,
            133_000_000_100_000_000u64.to_le_bytes(),
        ));
        props.extend(long_entry(PROP_IMPORTANCE, 2));
        props.extend(long_entry(PROP_SENSITIVITY, 1));
        put(&mut comp, "/__properties_version1.0", &props);

        put_text(&mut comp, "", PROP_SENDER_NAME, "Alice Sender");
        put_text(&mut comp, "", PROP_SENDER_ADDRESS_TYPE, "SMTP");
        put_text(
            &mut comp,
            "",
            PROP_SENDER_EMAIL_ADDRESS,
            "alice@example.com",
        );
        put_text(&mut comp, "", PROP_SENDER_SMTP_ADDRESS, "alice@example.com");
        put_text(&mut comp, "", PROP_SENT_REPRESENTING_NAME, "Team Mailbox");
        put_text(
            &mut comp,
            "",
            PROP_TRANSPORT_HEADERS,
            "Received: from x\r\nSubject: Hi",
        );
        put_text(&mut comp, "", PROP_CONVERSATION_TOPIC, "Topic");
        put(
            &mut comp,
            &format!("/__substg1.0_{PROP_CONVERSATION_INDEX:04X}{PT_BINARY:04X}"),
            &[1, 2, 0xAB],
        );

        add_recipient(
            &mut comp,
            0,
            Some(1),
            "Bob Receiver",
            Some("SMTP"),
            Some("bob@example.com"),
            None,
        );
        add_recipient(
            &mut comp,
            1,
            Some(2),
            "Dan",
            Some("EX"),
            Some("/O=X/CN=DAN"),
            None,
        );
        add_recipient(
            &mut comp,
            2,
            Some(3),
            "Eve",
            None,
            None,
            Some("eve@example.com"),
        );
        add_recipient(&mut comp, 3, Some(0), "Alice Sender", None, None, None);
        add_recipient(&mut comp, 4, None, "No type", None, None, None);
        add_recipient(
            &mut comp,
            5,
            Some(1),
            "Second To",
            None,
            None,
            Some("to2@example.com"),
        );
        drop(comp);

        let mut comp = cfb::open(&path).expect("open CFB");
        let env = extract_envelope(&mut comp);

        let sender = env.sender.expect("sender");
        assert_eq!(sender.display_name.as_deref(), Some("Alice Sender"));
        assert_eq!(sender.address_type.as_deref(), Some("SMTP"));
        assert_eq!(sender.email_address.as_deref(), Some("alice@example.com"));
        assert_eq!(sender.smtp_address.as_deref(), Some("alice@example.com"));

        let represented = env.sent_representing.expect("sent representing");
        assert_eq!(represented.display_name.as_deref(), Some("Team Mailbox"));
        assert_eq!(represented.smtp_address, None);

        assert_eq!(env.submit_time, Some(133_000_000_000_000_000));
        assert_eq!(env.delivery_time, Some(133_000_000_100_000_000));
        assert_eq!(env.importance, Some(2));
        assert_eq!(env.sensitivity, Some(1));
        assert_eq!(env.conversation_topic.as_deref(), Some("Topic"));
        assert_eq!(env.conversation_index.as_deref(), Some(&[1u8, 2, 0xAB][..]));
        assert_eq!(
            env.transport_headers.as_deref(),
            Some("Received: from x\r\nSubject: Hi")
        );

        // Storage order, To/Cc/Bcc only; the originator row and the untyped row are counted.
        let kinds: Vec<RecipientKind> = env.recipients.iter().map(|r| r.kind).collect();
        assert_eq!(
            kinds,
            vec![
                RecipientKind::To,
                RecipientKind::Cc,
                RecipientKind::Bcc,
                RecipientKind::To
            ]
        );
        assert_eq!(env.recipients_unlisted, 2);
        assert_eq!(
            env.recipients[0].address.display_name.as_deref(),
            Some("Bob Receiver")
        );
        assert_eq!(
            env.recipients[1].address.address_type.as_deref(),
            Some("EX")
        );
        assert_eq!(env.recipients[1].address.smtp_address, None);
        assert_eq!(
            env.recipients[2].address.smtp_address.as_deref(),
            Some("eve@example.com")
        );
        assert_eq!(
            env.recipients[3].address.display_name.as_deref(),
            Some("Second To")
        );
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn a_flagged_recipient_is_listed_and_an_unknown_flag_is_not() {
        let path = temp_file("flags");
        let mut comp = cfb::create(&path).expect("create CFB");
        put(&mut comp, "/__properties_version1.0", &[0u8; 32]);
        add_recipient(
            &mut comp,
            0,
            Some(1 | 0x1000_0000),
            "Resent To",
            None,
            None,
            Some("a@example.com"),
        );
        add_recipient(
            &mut comp,
            1,
            Some(2 | i32::MIN),
            "Submitted Cc",
            None,
            None,
            Some("b@example.com"),
        );
        add_recipient(
            &mut comp,
            2,
            Some(1 | 0x2000_0000),
            "Unknown flag",
            None,
            None,
            None,
        );
        drop(comp);

        let mut comp = cfb::open(&path).expect("open CFB");
        let env = extract_envelope(&mut comp);
        let kinds: Vec<RecipientKind> = env.recipients.iter().map(|r| r.kind).collect();
        assert_eq!(kinds, vec![RecipientKind::To, RecipientKind::Cc]);
        assert_eq!(
            env.recipients[0].address.display_name.as_deref(),
            Some("Resent To")
        );
        assert_eq!(env.recipients_unlisted, 1);
        assert!(!env.recipients_incomplete);
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn a_recipient_without_a_readable_type_marks_the_list_incomplete() {
        let path = temp_file("notype");
        let mut comp = cfb::create(&path).expect("create CFB");
        put(&mut comp, "/__properties_version1.0", &[0u8; 32]);
        add_recipient(&mut comp, 0, None, "No type", None, None, None);
        drop(comp);

        let mut comp = cfb::open(&path).expect("open CFB");
        let env = extract_envelope(&mut comp);
        assert!(env.recipients.is_empty());
        assert_eq!(env.recipients_unlisted, 1);
        assert!(env.recipients_incomplete);
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn wrongly_typed_fixed_properties_are_ignored() {
        let path = temp_file("wrongtype");
        let mut comp = cfb::create(&path).expect("create CFB");
        let mut props = vec![0u8; 32];
        // Importance stored as a time, not a long: not read as an importance.
        props.extend(entry(PT_SYSTIME, PROP_IMPORTANCE, [0u8; 8]));
        put(&mut comp, "/__properties_version1.0", &props);
        drop(comp);
        let mut comp = cfb::open(&path).expect("open CFB");
        assert_eq!(extract_envelope(&mut comp).importance, None);
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }
}
