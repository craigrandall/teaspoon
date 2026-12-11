//! Builds the planner's source tree from `.msg` input (M4b-3): subjects, times, attachment names,
//! and embedded messages, read through the custom MS-OXMSG layer. A directory input mirrors its
//! subdirectories as folders. Names are read into memory only; nothing is printed.
//!
//! M4c adds two things for the export writer: the map from each top-level message's source ID to
//! the `.msg` file it came from, and the reader of one message's content when the writer needs
//! it. Since M4f that reader is [`open_message`]: it returns the content (with a descriptor for
//! each attachment, never its bytes) together with a handle that streams one attachment's data
//! at a time. [`read_message_content`] is the content-only convenience over it.

use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use crate::dry_run::{
    InternetIdTracker, PROP_ATTACH_FILENAME, PROP_ATTACH_LONG_FILENAME, PROP_DELIVERY_TIME,
    PROP_INTERNET_MESSAGE_ID, PROP_SUBJECT, PROP_SUBMIT_TIME, SourceCensus, strip_subject_marker,
};
use crate::model::{AttachmentInfo, MessageContent};
use crate::oxmsg_classify::{
    EMBEDDED_OBJECT_STORAGE_NAME, OxmsgEntryKind, OxmsgEntryScope, cfb_entry_name,
    classify_oxmsg_entry,
};
use crate::oxmsg_decode::{
    DecodedFixedValue, decode_fixed_value, decode_properties_stream, expected_variable_stream_path,
    extract_string8_codepage, properties_stream_header_len, read_stream_bytes, stream_len,
};
use crate::oxmsg_envelope::extract_envelope_at;
use crate::oxmsg_extract::{read_body_forms_at, read_string_property};
use crate::plan::{SourceAttachment, SourceFolder, SourceMessage};
use crate::shared::{
    ATTACH_METHOD_EMBEDDED_MESSAGE, CompoundFile, MAX_DIRECTORY_DEPTH, PROP_ATTACH_CONTENT_ID,
    PROP_ATTACH_DATA_BINARY, PROP_ATTACH_METHOD, is_msg_file, run_contained,
};

/// Deepest embedded-message nesting read.
const MAX_EMBEDDED_READ_DEPTH: usize = 8;

/// Source ID of each top-level message (one that came from a `.msg` file of its own) to that file.
pub(crate) type MsgFileMap = BTreeMap<u64, PathBuf>;

struct Builder {
    next_id: u64,
    census: SourceCensus,
    ids: InternetIdTracker,
    files: MsgFileMap,
}

/// Builds the source tree for a single `.msg` file or a directory of them (recursively), plus the
/// map from each message's source ID to its file.
pub(crate) fn build_msg_export_source(
    input: &Path,
) -> Result<(SourceFolder, SourceCensus, MsgFileMap)> {
    let mut b = Builder {
        next_id: 0,
        census: SourceCensus::default(),
        ids: InternetIdTracker::default(),
        files: MsgFileMap::new(),
    };
    let root = if input.is_dir() {
        b.folder_from_dir(input, 0)?
    } else {
        let mut folder = SourceFolder {
            id: b.bump(),
            name: String::new(),
            folders: Vec::new(),
            messages: Vec::new(),
        };
        // A single file that cannot be read stays an error of the run, not a `failed` record.
        match b.message_from_file(input) {
            Some(message) => folder.messages.push(message),
            None => b.census.open_errors += 1,
        }
        folder
    };
    Ok((root, b.census, b.files))
}

/// Builds the source tree for a single `.msg` file or a directory of them (recursively).
pub(crate) fn build_msg_tree(input: &Path) -> Result<(SourceFolder, SourceCensus)> {
    let (root, census, _files) = build_msg_export_source(input)?;
    Ok((root, census))
}

/// Storage paths of the attachments directly under `base`, sorted: the order the planner's
/// source attachments and the model's descriptors share.
fn attachment_storage_paths(comp: &CompoundFile, base: &Path) -> Vec<PathBuf> {
    let mut paths: Vec<PathBuf> = comp
        .walk()
        .filter(|e| {
            e.path().parent() == Some(base)
                && matches!(
                    classify_oxmsg_entry(&cfb_entry_name(e.path()), e.is_root()),
                    OxmsgEntryKind::AttachmentStorage
                )
        })
        .map(|e| e.path().to_path_buf())
        .collect();
    paths.sort();
    paths
}

impl Builder {
    fn bump(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }

    fn folder_from_dir(&mut self, dir: &Path, depth: usize) -> Result<SourceFolder> {
        let mut entries: Vec<PathBuf> = Vec::new();
        for entry in std::fs::read_dir(dir).context("failed to read input directory")? {
            match entry {
                Ok(entry) => entries.push(entry.path()),
                // A directory entry that cannot be read is input that was not looked at: counted.
                Err(_) => self.census.open_errors += 1,
            }
        }
        entries.sort();

        let mut folder = SourceFolder {
            id: self.bump(),
            name: dir
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            folders: Vec::new(),
            messages: Vec::new(),
        };
        for path in entries {
            if path.is_dir() {
                if depth < MAX_DIRECTORY_DEPTH {
                    self.census.subdirectories_mirrored += 1;
                    let sub = self.folder_from_dir(&path, depth + 1)?;
                    folder.folders.push(sub);
                } else {
                    // Not entered: link loops must not recurse without bound. Counted.
                    self.census.directories_beyond_depth_cap += 1;
                }
            } else if is_msg_file(&path) {
                let message = match self.message_from_file(&path) {
                    Some(message) => message,
                    None => self.unreadable_message(&path),
                };
                folder.messages.push(message);
            }
        }
        Ok(folder)
    }

    /// The message of one `.msg` file, or `None` when it cannot be read ([`open_message_file`])
    /// or the reader panicked on it.
    fn message_from_file(&mut self, path: &Path) -> Option<SourceMessage> {
        let message = run_contained(|| {
            let mut comp = open_message_file(path)?;
            Some(self.read_message(&mut comp, Path::new("/"), OxmsgEntryScope::Message, 0))
        })
        .flatten()?;
        self.files.insert(message.id, path.to_path_buf());
        Some(message)
    }

    /// The placeholder for a file that cannot be read in a directory input: no subject, time, or
    /// attachments. The export writes it as a `failed` message.
    fn unreadable_message(&mut self, path: &Path) -> SourceMessage {
        let id = self.bump();
        self.files.insert(id, path.to_path_buf());
        self.census.unreadable_messages.insert(id);
        SourceMessage {
            id,
            subject: None,
            time: None,
            attachments: Vec::new(),
        }
    }

    /// Reads the message whose own streams live directly under `base` (`/` for the file's
    /// message, an embedded-object storage for a nested one).
    fn read_message(
        &mut self,
        comp: &mut CompoundFile,
        base: &Path,
        scope: OxmsgEntryScope,
        depth: usize,
    ) -> SourceMessage {
        let header_len = properties_stream_header_len(scope).unwrap_or(32);
        let codepage = extract_string8_codepage(comp, base, header_len).codepage;

        let subject = read_string_property(comp, base, PROP_SUBJECT, codepage).map(|raw| {
            let (text, marker) = strip_subject_marker(&raw);
            if marker {
                self.census.subject_markers_stripped += 1;
            }
            text.to_string()
        });
        if depth == 0 {
            let internet_id = read_string_property(comp, base, PROP_INTERNET_MESSAGE_ID, codepage);
            self.ids.note(internet_id.as_deref(), &mut self.census);
        }
        let time = message_time(comp, base, header_len);
        let id = self.bump();
        let attachments = self.read_attachments(comp, base, codepage, depth);
        SourceMessage {
            id,
            subject,
            time,
            attachments,
        }
    }

    fn read_attachments(
        &mut self,
        comp: &mut CompoundFile,
        base: &Path,
        codepage: u32,
        depth: usize,
    ) -> Vec<SourceAttachment> {
        let paths = attachment_storage_paths(comp, base);

        let mut attachments = Vec::with_capacity(paths.len());
        for attach_path in paths {
            let method = attach_method(comp, &attach_path);
            let embedded_path = attach_path.join(EMBEDDED_OBJECT_STORAGE_NAME);
            let is_nested_message = method == Some(ATTACH_METHOD_EMBEDDED_MESSAGE)
                && depth < MAX_EMBEDDED_READ_DEPTH
                && read_stream_bytes(comp, &embedded_path.join("__properties_version1.0"))
                    .is_some();
            let embedded = if is_nested_message {
                Some(self.read_message(
                    comp,
                    &embedded_path,
                    OxmsgEntryScope::EmbeddedObject,
                    depth + 1,
                ))
            } else {
                None
            };

            let name =
                read_string_property(comp, &attach_path, PROP_ATTACH_LONG_FILENAME, codepage)
                    .or_else(|| {
                        read_string_property(comp, &attach_path, PROP_ATTACH_FILENAME, codepage)
                    })
                    .filter(|n| !n.trim().is_empty());
            if embedded.is_none() && name.is_none() {
                self.census.attachments_without_name += 1;
            }
            let id = self.bump();
            attachments.push(SourceAttachment { id, name, embedded });
        }
        attachments
    }
}

/// An open `.msg`: the content the export writes, and a handle that streams attachment data one
/// attachment at a time. Holds the open container and the storage paths, never attachment bytes.
pub(crate) struct OpenMessage {
    pub(crate) content: MessageContent,
    pub(crate) attachments: MsgAttachments<'static>,
}

/// The container a handle reads from: the file's own, or the one borrowed from the handle of the
/// message this one is embedded in (M4f-2a), so a nested message is read through the same open
/// file.
enum Container<'a> {
    Owned(CompoundFile),
    Borrowed(&'a mut CompoundFile),
}

impl Container<'_> {
    fn get(&self) -> &CompoundFile {
        match self {
            Container::Owned(comp) => comp,
            Container::Borrowed(comp) => comp,
        }
    }

    fn get_mut(&mut self) -> &mut CompoundFile {
        match self {
            Container::Owned(comp) => comp,
            Container::Borrowed(comp) => comp,
        }
    }
}

/// Streams the data of one message's top-level attachments, by position in storage order (the
/// order of [`MessageContent::attachments`] and of the planner's source attachments), and opens
/// the ones that are embedded messages.
pub(crate) struct MsgAttachments<'a> {
    comp: Container<'a>,
    paths: Vec<PathBuf>,
}

/// An embedded message opened through its parent's handle: its content (with a descriptor for
/// each of its attachments) and a handle on its own attachments.
pub(crate) struct EmbeddedOpen<'a> {
    pub(crate) content: MessageContent,
    pub(crate) attachments: MsgAttachments<'a>,
}

impl MsgAttachments<'_> {
    /// The data of attachment `index` as a stream, with the length its directory entry declares.
    /// `None` when the index is out of range or there is no data stream that can be opened.
    pub(crate) fn open_data(&mut self, index: usize) -> Option<(impl Read, u64)> {
        let path =
            expected_variable_stream_path(self.paths.get(index)?, PROP_ATTACH_DATA_BINARY, 0x0102);
        let len = stream_len(self.comp.get(), &path)?;
        let stream = self.comp.get_mut().open_stream(&path).ok()?;
        Some((stream, len))
    }

    /// Opens attachment `index` as an embedded message: its content as stored (read from its own
    /// storage, with its own header lengths and recipients), and a handle on its attachments.
    /// `None` when the index is out of range or the attachment has no message storage with a
    /// properties stream. The handle borrows this one, so only one level is read at a time.
    pub(crate) fn open_embedded(&mut self, index: usize) -> Option<EmbeddedOpen<'_>> {
        let attach_path = self.paths.get(index)?.clone();
        let base = attach_path.join(EMBEDDED_OBJECT_STORAGE_NAME);
        let comp = self.comp.get_mut();
        read_stream_bytes(comp, &base.join("__properties_version1.0"))?;
        let (content, paths) = read_message_at(comp, &base, OxmsgEntryScope::EmbeddedObject);
        Some(EmbeddedOpen {
            content,
            attachments: MsgAttachments {
                comp: Container::Borrowed(comp),
                paths,
            },
        })
    }
}

/// The content of the message whose own streams live directly under `base`, and the storage paths
/// of its attachments (in the order of the content's descriptors). `scope` says which kind of
/// properties stream header to expect.
fn read_message_at(
    comp: &mut CompoundFile,
    base: &Path,
    scope: OxmsgEntryScope,
) -> (MessageContent, Vec<PathBuf>) {
    let header_len = properties_stream_header_len(scope).unwrap_or(32);
    let codepage = extract_string8_codepage(comp, base, header_len).codepage;

    let subject = read_string_property(comp, base, PROP_SUBJECT, codepage)
        .map(|raw| strip_subject_marker(&raw).0.to_string());
    let internet_message_id = read_string_property(comp, base, PROP_INTERNET_MESSAGE_ID, codepage)
        .filter(|id| !id.trim().is_empty());
    let time_filetime = message_time(comp, base, header_len);
    let bodies = read_body_forms_at(comp, base, header_len, codepage);
    let envelope = extract_envelope_at(comp, base, header_len);
    let paths = attachment_storage_paths(comp, base);
    let attachments: Vec<AttachmentInfo> = paths
        .iter()
        .map(|p| read_attachment_info(comp, p, codepage))
        .collect();
    (
        MessageContent {
            subject,
            internet_message_id,
            time_filetime,
            bodies,
            envelope,
            attachments,
            body_form_unreadable: false,
        },
        paths,
    )
}

fn read_attachment_info(
    comp: &mut CompoundFile,
    attach_path: &Path,
    codepage: u32,
) -> AttachmentInfo {
    AttachmentInfo {
        method: attach_method(comp, attach_path),
        content_id: read_string_property(comp, attach_path, PROP_ATTACH_CONTENT_ID, codepage)
            .filter(|id| !id.trim().is_empty()),
        data_len: stream_len(
            comp,
            &expected_variable_stream_path(attach_path, PROP_ATTACH_DATA_BINARY, 0x0102),
        ),
    }
}

/// Opens one top-level message for export (M4c, M4e-2b, M4f): subject, Internet message ID,
/// time, the body forms as stored (plain text, native HTML, decompressed RTF, and the Internet
/// code page), the envelope, and a descriptor for each attachment. Content stays in memory and
/// goes only into the archive directory the user named; attachment data is not read here.
pub(crate) fn open_message(path: &Path) -> Result<OpenMessage> {
    run_contained(|| {
        let mut comp = open_message_file(path)?;
        let (content, paths) = read_message_at(&mut comp, Path::new("/"), OxmsgEntryScope::Message);
        Some(OpenMessage {
            content,
            attachments: MsgAttachments {
                comp: Container::Owned(comp),
                paths,
            },
        })
    })
    .flatten()
    .context("failed to open a .msg file for export")
}

/// Opens a `.msg` file as a message: it must be a compound file with a root properties stream at
/// least as long as its header. `None` otherwise.
fn open_message_file(path: &Path) -> Option<CompoundFile> {
    let mut comp = cfb::open(path).ok()?;
    let header_len = properties_stream_header_len(OxmsgEntryScope::Message).unwrap_or(32);
    let bytes = read_stream_bytes(&mut comp, Path::new("/__properties_version1.0"))?;
    decode_properties_stream(&bytes, header_len)?;
    Some(comp)
}

/// The content of one message without a handle on its attachment data. Kept for callers that
/// need only the content (the tests here); the export uses [`open_message`].
#[allow(dead_code)]
pub(crate) fn read_message_content(path: &Path) -> Result<MessageContent> {
    open_message(path).map(|open| open.content)
}

/// Delivery time, falling back to submit time, as FILETIME ticks.
fn message_time(comp: &mut CompoundFile, base: &Path, header_len: usize) -> Option<i64> {
    let bytes = read_stream_bytes(comp, &base.join("__properties_version1.0"))?;
    let decoded = decode_properties_stream(&bytes, header_len)?;
    let find = |wanted: u16| -> Option<i64> {
        decoded.entries.iter().find_map(|entry| {
            if entry.property_id != wanted || entry.property_type != 0x0040 {
                return None;
            }
            match decode_fixed_value(entry.property_type, &entry.tail) {
                Some(DecodedFixedValue::SysTime(ticks)) => i64::try_from(ticks).ok(),
                _ => None,
            }
        })
    };
    find(PROP_DELIVERY_TIME).or_else(|| find(PROP_SUBMIT_TIME))
}

fn attach_method(comp: &mut CompoundFile, attach_path: &Path) -> Option<i32> {
    let bytes = read_stream_bytes(comp, &attach_path.join("__properties_version1.0"))?;
    let header_len = properties_stream_header_len(OxmsgEntryScope::Attachment).unwrap_or(8);
    let decoded = decode_properties_stream(&bytes, header_len)?;
    decoded.entries.iter().find_map(|entry| {
        if entry.property_id != PROP_ATTACH_METHOD || entry.property_type != 0x0003 {
            return None;
        }
        match decode_fixed_value(entry.property_type, &entry.tail) {
            Some(DecodedFixedValue::Long(v)) => Some(v),
            _ => None,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::{Policy, plan_export, verify_plan};
    use std::io::Write;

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

    /// A message with a marker-prefixed subject, a delivery time, a plain-text body, one file
    /// attachment, and one embedded message.
    fn write_synthetic_msg(path: &Path) {
        let mut comp = cfb::create(path).expect("create CFB");
        let ticks: u64 = 133_000_000_000_000_000;
        let mut props = vec![0u8; 32];
        props.extend(entry(0x0040, PROP_DELIVERY_TIME, ticks.to_le_bytes()));
        put(&mut comp, "/__properties_version1.0", &props);
        put(
            &mut comp,
            "/__substg1.0_0037001F",
            &utf16("\u{1}\u{4}RE: Hello"),
        );
        put(&mut comp, "/__substg1.0_1000001F", &utf16("Body text"));

        comp.create_storage("/__attach_version1.0_#00000000")
            .expect("create attachment storage");
        let mut a0 = vec![0u8; 8];
        a0.extend(entry(0x0003, PROP_ATTACH_METHOD, [1, 0, 0, 0, 0, 0, 0, 0]));
        put(
            &mut comp,
            "/__attach_version1.0_#00000000/__properties_version1.0",
            &a0,
        );
        put(
            &mut comp,
            "/__attach_version1.0_#00000000/__substg1.0_3707001F",
            &utf16("report.pdf"),
        );

        comp.create_storage("/__attach_version1.0_#00000001")
            .expect("create attachment storage");
        let mut a1 = vec![0u8; 8];
        a1.extend(entry(0x0003, PROP_ATTACH_METHOD, [5, 0, 0, 0, 0, 0, 0, 0]));
        put(
            &mut comp,
            "/__attach_version1.0_#00000001/__properties_version1.0",
            &a1,
        );
        comp.create_storage("/__attach_version1.0_#00000001/__substg1.0_3701000D")
            .expect("create embedded storage");
        put(
            &mut comp,
            "/__attach_version1.0_#00000001/__substg1.0_3701000D/__properties_version1.0",
            &[0u8; 24],
        );
        put(
            &mut comp,
            "/__attach_version1.0_#00000001/__substg1.0_3701000D/__substg1.0_0037001F",
            &utf16("Inner"),
        );
    }

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("tsp-src-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    #[test]
    fn a_synthetic_message_is_read_with_subject_time_and_attachments() {
        let dir = temp_dir("one");
        let file = dir.join("m.msg");
        write_synthetic_msg(&file);

        let (tree, census) = build_msg_tree(&file).expect("build tree");
        assert_eq!(tree.messages.len(), 1);
        let m = &tree.messages[0];
        assert_eq!(m.subject.as_deref(), Some("RE: Hello"));
        assert_eq!(m.time, Some(133_000_000_000_000_000));
        assert_eq!(census.subject_markers_stripped, 1);
        assert_eq!(census.internet_id_missing, 1);
        assert_eq!(m.attachments.len(), 2);
        assert_eq!(m.attachments[0].name.as_deref(), Some("report.pdf"));
        assert!(m.attachments[0].embedded.is_none());
        let inner = m.attachments[1]
            .embedded
            .as_ref()
            .expect("embedded message");
        assert_eq!(inner.subject.as_deref(), Some("Inner"));
        assert_eq!(census.attachments_without_name, 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_directory_mirrors_its_subdirectories_and_plans_cleanly() {
        let dir = temp_dir("tree");
        std::fs::create_dir_all(dir.join("sub")).expect("create subdirectory");
        write_synthetic_msg(&dir.join("a.msg"));
        write_synthetic_msg(&dir.join("sub").join("b.msg"));
        std::fs::write(dir.join("notes.txt"), b"not a message").expect("write other file");
        std::fs::write(dir.join("broken.msg"), b"not a compound file").expect("write broken");

        let (tree, census) = build_msg_tree(&dir).expect("build tree");
        assert_eq!(census.subdirectories_mirrored, 1);
        // The broken file is a placeholder in the tree, not an uncounted gap.
        assert_eq!(census.open_errors, 0);
        assert_eq!(census.unreadable_messages.len(), 1);
        assert_eq!(tree.messages.len(), 2);
        assert_eq!(tree.folders.len(), 1);
        assert_eq!(tree.folders[0].messages.len(), 1);

        let policy = Policy::new(40);
        let plan = plan_export(&tree, &policy);
        assert_eq!(verify_plan(&plan, &policy).violations(), 0);
        // Two identical subjects in different folders do not collide; within one folder the
        // message directory holds an attachments folder with the file and the embedded message.
        let names: Vec<String> = plan
            .entries
            .iter()
            .map(|e| e.components.join("/"))
            .collect();
        assert!(names.contains(&"RE_ Hello".to_string()));
        assert!(names.contains(&"RE_ Hello/attachments/report.pdf".to_string()));
        assert!(names.contains(&"RE_ Hello/attachments/Inner".to_string()));
        assert!(names.contains(&"sub".to_string()));
        assert!(names.contains(&"sub/RE_ Hello".to_string()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn each_top_level_message_is_mapped_to_its_file() {
        let dir = temp_dir("files");
        std::fs::create_dir_all(dir.join("sub")).expect("create subdirectory");
        write_synthetic_msg(&dir.join("a.msg"));
        write_synthetic_msg(&dir.join("sub").join("b.msg"));

        let (tree, _census, files) = build_msg_export_source(&dir).expect("build source");
        assert_eq!(files.len(), 2);
        let top = tree.messages[0].id;
        let nested = tree.folders[0].messages[0].id;
        assert_eq!(files.get(&top), Some(&dir.join("a.msg")));
        assert_eq!(files.get(&nested), Some(&dir.join("sub").join("b.msg")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn message_content_is_read_for_export() {
        let dir = temp_dir("content");
        let file = dir.join("m.msg");
        write_synthetic_msg(&file);

        let content = read_message_content(&file).expect("read content");
        assert_eq!(content.subject.as_deref(), Some("RE: Hello"));
        assert_eq!(content.time_filetime, Some(133_000_000_000_000_000));
        assert_eq!(content.internet_message_id, None);
        assert_eq!(content.bodies.plain_text.as_deref(), Some("Body text"));
        assert!(content.bodies.native_html.is_none());
        assert!(content.bodies.rtf.is_none());
        assert!(!content.bodies.rtf_decompression_failed);
        assert!(content.bodies.native_html_code_page.is_none());
        assert_eq!(
            content.envelope.delivery_time,
            Some(133_000_000_000_000_000)
        );
        assert_eq!(content.envelope.submit_time, None);
        assert_eq!(content.envelope.sender, None);
        assert!(content.envelope.recipients.is_empty());

        std::fs::write(dir.join("broken.msg"), b"not a compound file").expect("write broken");
        assert!(read_message_content(&dir.join("broken.msg")).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn body_forms_are_read_as_stored() {
        let dir = temp_dir("forms");
        let file = dir.join("f.msg");
        {
            let mut comp = cfb::create(&file).expect("create CFB");
            let mut props = vec![0u8; 32];
            let mut code_page = [0u8; 8];
            code_page[..4].copy_from_slice(&1252i32.to_le_bytes());
            props.extend(entry(0x0003, 0x3FDE, code_page));
            put(&mut comp, "/__properties_version1.0", &props);
            put(&mut comp, "/__substg1.0_1000001F", &utf16("plain"));
            put(&mut comp, "/__substg1.0_10130102", b"<p>caf\xe9</p>");
            // Too short to decompress: the form exists and is unusable.
            put(&mut comp, "/__substg1.0_10090102", b"short");
        }
        let content = read_message_content(&file).expect("read content");
        assert_eq!(content.bodies.plain_text.as_deref(), Some("plain"));
        assert_eq!(
            content.bodies.native_html.as_deref(),
            Some(&b"<p>caf\xe9</p>"[..])
        );
        assert_eq!(content.bodies.native_html_code_page, Some(1252));
        assert!(content.bodies.rtf.is_none());
        assert!(content.bodies.rtf_decompression_failed);

        // Zero-length binary streams are absent; a zero-length plain body stays `Some("")`.
        let empty = dir.join("e.msg");
        {
            let mut comp = cfb::create(&empty).expect("create CFB");
            put(&mut comp, "/__properties_version1.0", &[0u8; 32]);
            put(&mut comp, "/__substg1.0_1000001F", &[]);
            put(&mut comp, "/__substg1.0_10130102", &[]);
            put(&mut comp, "/__substg1.0_10090102", &[]);
        }
        let content = read_message_content(&empty).expect("read content");
        assert_eq!(content.bodies.plain_text.as_deref(), Some(""));
        assert!(content.bodies.native_html.is_none());
        assert!(content.bodies.rtf.is_none());
        assert!(!content.bodies.rtf_decompression_failed);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn stream_lengths_come_from_the_directory_entry_and_by_draining() {
        use crate::oxmsg_decode::drain_stream_len;
        let dir = temp_dir("streamlen");
        let file = dir.join("s.msg");
        {
            let mut comp = cfb::create(&file).expect("create CFB");
            put(&mut comp, "/data", &vec![7u8; 70_000]);
            put(&mut comp, "/empty", &[]);
            comp.create_storage("/store").expect("create storage");
        }
        let mut comp = cfb::open(&file).expect("open");
        assert_eq!(stream_len(&comp, Path::new("/data")), Some(70_000));
        assert_eq!(stream_len(&comp, Path::new("/empty")), Some(0));
        assert_eq!(stream_len(&comp, Path::new("/store")), None);
        assert_eq!(stream_len(&comp, Path::new("/missing")), None);
        assert_eq!(
            drain_stream_len(&mut comp, Path::new("/data")),
            Some(70_000)
        );
        assert_eq!(drain_stream_len(&mut comp, Path::new("/empty")), Some(0));
        assert_eq!(drain_stream_len(&mut comp, Path::new("/store")), None);
        assert_eq!(drain_stream_len(&mut comp, Path::new("/missing")), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn directories_below_the_depth_cap_are_counted_not_skipped_silently() {
        let root = temp_dir("deep");
        let mut dir = root.clone();
        // Two levels more than the cap: the first is seen and counted, the second never reached.
        for _ in 0..(MAX_DIRECTORY_DEPTH + 2) {
            dir.push("d");
        }
        std::fs::create_dir_all(&dir).expect("create the deep chain");
        write_synthetic_msg(&root.join("a.msg"));

        let (tree, census) = build_msg_tree(&root).expect("build tree");
        assert_eq!(tree.messages.len(), 1);
        assert_eq!(census.subdirectories_mirrored, MAX_DIRECTORY_DEPTH);
        assert_eq!(census.directories_beyond_depth_cap, 1);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn attachment_descriptors_and_data_streams_are_read_in_storage_order() {
        let dir = temp_dir("attdata");
        let file = dir.join("d.msg");
        let payload: Vec<u8> = (0..70_000u32).map(|i| (i % 251) as u8).collect();
        {
            let mut comp = cfb::create(&file).expect("create CFB");
            put(&mut comp, "/__properties_version1.0", &[0u8; 32]);
            let specs = [
                (1i32, Some(payload.as_slice()), Some("logo@x")),
                (6, None, None),
                (1, None, None),
            ];
            for (i, (method, data, cid)) in specs.into_iter().enumerate() {
                let storage = format!("/__attach_version1.0_#{i:08X}");
                comp.create_storage(&storage)
                    .expect("create attachment storage");
                let mut props = vec![0u8; 8];
                let mut value = [0u8; 8];
                value[..4].copy_from_slice(&method.to_le_bytes());
                props.extend(entry(0x0003, PROP_ATTACH_METHOD, value));
                put(
                    &mut comp,
                    &format!("{storage}/__properties_version1.0"),
                    &props,
                );
                if let Some(data) = data {
                    put(&mut comp, &format!("{storage}/__substg1.0_37010102"), data);
                }
                if let Some(cid) = cid {
                    put(
                        &mut comp,
                        &format!("{storage}/__substg1.0_3712001F"),
                        &utf16(cid),
                    );
                }
            }
        }
        let OpenMessage {
            content,
            mut attachments,
        } = open_message(&file).expect("open");
        assert_eq!(content.attachments.len(), 3);
        assert_eq!(
            content.attachments[0],
            AttachmentInfo {
                method: Some(1),
                content_id: Some("logo@x".to_string()),
                data_len: Some(70_000)
            }
        );
        assert_eq!(content.attachments[1].method, Some(6));
        assert_eq!(content.attachments[1].data_len, None);
        assert_eq!(
            content.attachments[2],
            AttachmentInfo {
                method: Some(1),
                content_id: None,
                data_len: None
            }
        );

        let (mut stream, len) = attachments.open_data(0).expect("data stream");
        assert_eq!(len, 70_000);
        let mut read_back = Vec::new();
        stream.read_to_end(&mut read_back).expect("read");
        assert_eq!(read_back, payload);
        drop(stream);
        assert!(attachments.open_data(1).is_none());
        assert!(attachments.open_data(2).is_none());
        assert!(attachments.open_data(9).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
