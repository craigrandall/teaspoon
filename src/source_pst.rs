//! Builds the planner's source tree from a PST (M4b-3): folder identity, display names, message
//! subjects and times, and attachment names from each message's attachment table. Content is
//! read into memory only; nothing is printed.
//!
//! Limits of `outlook-pst` v1.2.0, reported rather than hidden. The planner reads only the
//! attachment table (the dyn `Store` and `Message` API reaches no attachment), and that table
//! may carry only the short (8.3) file name (on `crkb.pst` that left 60% of the planned names
//! wrong). Since 0.1.46 the long name is read from the attachment object when the table has
//! none (`pst_names.rs`). The concrete route reads by-value attachment
//! bytes (`pst_attachments.rs`), but an embedded-message or OLE attachment fails to read
//! (`AttachmentMethodNotFound` on the tester), so those are planned as ordinary files, counted
//! as not opened, and recorded as not extracted by the export.
//!
//! String values are read through `pst_text.rs`, never through the crate's `to_string()` on a
//! `PT_STRING8` value (which reads every byte as Latin-1): the planned names and the exported
//! text use one decoder.

use std::path::Path;

use anyhow::{Context, Result};
use outlook_pst::ltp::prop_context::PropertyValue;
use outlook_pst::ltp::table_context::TableContext;
use outlook_pst::messaging::folder::Folder as PstFolder;
use outlook_pst::messaging::message::Message as PstMessage;
use outlook_pst::messaging::store::Store;
use outlook_pst::ndb::node_id::NodeId;

use crate::dry_run::{
    InternetIdTracker, PROP_ATTACH_FILENAME, PROP_ATTACH_LONG_FILENAME, PROP_DELIVERY_TIME,
    PROP_INTERNET_MESSAGE_ID, PROP_SUBJECT, PROP_SUBMIT_TIME, SourceCensus, strip_subject_marker,
};
use crate::oxmsg_decode::{PROP_INTERNET_CODEPAGE, PROP_MESSAGE_CODEPAGE};
use crate::plan::{SourceAttachment, SourceFolder, SourceMessage};
use crate::pst::{column_index, read_i32_at};
use crate::pst_attachments::open_unicode_pst;
use crate::pst_names::{AttachmentNames, NameFromObject, names_from_objects, pick_name};
use crate::pst_password::{PasswordOutcome, enforce, supplied_from_env};
use crate::pst_text::{TextReader, integer32, read_text_at};
use crate::shared::{
    ATTACH_METHOD_BY_VALUE, ATTACH_METHOD_EMBEDDED_MESSAGE, MAX_FOLDER_DEPTH, PROP_ATTACH_METHOD,
    contained, run_contained,
};

/// PidTagEntryId, injected into every folder's properties by the crate.
const PROP_ENTRY_ID: u16 = 0x0FFF;

/// PidTagDisplayName: a folder's name.
const PROP_DISPLAY_NAME: u16 = 0x3001;

/// PidTagContentCount: how many messages a folder says it holds.
const PROP_CONTENT_COUNT: u16 = 0x3602;

/// PidTagSubfolders: whether a folder says it has subfolders.
const PROP_SUBFOLDERS: u16 = 0x360A;

/// The node type is the low five bits of a node ID (MS-PST 2.2.2.1); `0x03` is a search folder.
const NID_TYPE_MASK: u32 = 0x1F;
const NID_TYPE_SEARCH_FOLDER: u32 = 0x03;

struct PstBuilder {
    census: SourceCensus,
    ids: InternetIdTracker,
    next_attachment_id: u64,
    /// Reads every string; its counts go into the census when the tree is done.
    text: TextReader,
    /// Reads an attachment's long name from the attachment object when the table has none
    /// (0.1.46); `None` plans the table's names only (a Unicode store that cannot be read again).
    names: Option<Box<dyn AttachmentNames>>,
}

/// Builds the source tree for the IPM subtree of a Unicode PST, for a dry run. An ANSI-format PST
/// is refused with `AnsiPstRefusal` (exit status 2) before anything else is read, as the export
/// refuses it, so a plan is never printed for a file that no export will carry out.
pub(crate) fn build_pst_tree(path: &Path) -> Result<(SourceFolder, SourceCensus)> {
    // The same open the export uses; only its refusal matters here, the store is opened below.
    open_unicode_pst(path)?;
    let opened = contained(|| outlook_pst::open_store(path), "opening the PST")?;
    let store = opened.context("failed to open PST")?;

    // Refuse a password-protected PST unless the password in TSP_PST_PASSWORD verifies
    // (MS-PST 2.4.3.3). A refusal is an early `?` return.
    let supplied = supplied_from_env()?;
    let check = || enforce(store.as_ref(), supplied);
    let outcome = contained(check, "checking the PST password")??;
    // The attachment-name reader the export uses, so a dry run plans the names the export will
    // write.
    build_pst_tree_from(store.as_ref(), outcome, names_from_objects(path))
}

/// Builds the source tree from an open store whose password has already been checked. The
/// export calls this with its own concrete Unicode store, so the plan and the export read one
/// store. `names` reads an attachment's long name from the attachment object when the table has
/// none (`None` plans the table's names only).
pub(crate) fn build_pst_tree_from(
    store: &dyn Store,
    outcome: PasswordOutcome,
    names: Option<Box<dyn AttachmentNames>>,
) -> Result<(SourceFolder, SourceCensus)> {
    let ipm_id = store
        .properties()
        .ipm_sub_tree_entry_id()
        .context("PST has no IPM subtree entry ID")?;
    let open_ipm = || store.open_folder(&ipm_id);
    let ipm_result = contained(open_ipm, "opening the IPM subtree")?;
    let ipm = ipm_result.context("failed to open IPM subtree")?;

    let mut builder = PstBuilder {
        census: SourceCensus {
            pst_password: Some(outcome),
            ..SourceCensus::default()
        },
        ids: InternetIdTracker::default(),
        next_attachment_id: 0,
        text: TextReader::new(),
        names,
    };
    let walk = || builder.folder(store, ipm.as_ref(), 0);
    let root = contained(walk, "planning the folder tree")?;
    builder.census.string8 = builder.text.stats.clone();
    if let Some(names) = &builder.names {
        builder.census.string8.add(&names.text_stats());
    }
    Ok((root, builder.census))
}

/// Delivery time, falling back to submit time, as FILETIME ticks.
pub(crate) fn message_time(message: &dyn PstMessage) -> Option<i64> {
    let properties = message.properties();
    [PROP_DELIVERY_TIME, PROP_SUBMIT_TIME]
        .into_iter()
        .find_map(|id| match properties.get(id) {
            Some(PropertyValue::Time(ticks)) => Some(*ticks),
            _ => None,
        })
}

impl PstBuilder {
    fn folder(&mut self, store: &dyn Store, folder: &dyn PstFolder, depth: usize) -> SourceFolder {
        let properties = folder.properties();
        let nid = u32::from(properties.node_id());

        // Folder identity spike: what the crate exposes for a folder.
        if nid == 0 {
            self.census.folder_identity_unavailable += 1;
        } else {
            self.census.folder_identity_nid += 1;
        }
        if properties.get(PROP_ENTRY_ID).is_some() {
            self.census.folder_identity_entry_id += 1;
        }
        let search_folder = nid & NID_TYPE_MASK == NID_TYPE_SEARCH_FOLDER;
        if search_folder {
            self.census.search_folders += 1;
        }
        let stated_messages = match properties.get(PROP_CONTENT_COUNT) {
            Some(PropertyValue::Integer32(count)) => Some(*count),
            _ => None,
        };
        let has_subfolders = match properties.get(PROP_SUBFOLDERS) {
            Some(PropertyValue::Boolean(value)) => Some(*value),
            _ => None,
        };
        // Rows the crate gave. It reports a table it cannot read as no table at all.
        let mut content_rows = 0usize;
        let mut hierarchy_rows = 0usize;
        self.text.use_fallback_codepage();
        let name = match properties
            .get(PROP_DISPLAY_NAME)
            .and_then(|value| self.text.text(value))
        {
            Some(name) => name,
            None => {
                self.census.folder_name_read_errors += 1;
                String::new()
            }
        };

        let mut messages = Vec::new();
        if let Some(contents) = folder.contents_table() {
            for row in contents.rows_matrix() {
                content_rows += 1;
                let message_nid = u32::from(row.id());
                // A panic in the crate while opening or reading the message is contained. A
                // message that cannot be opened is not dropped: it gets a placeholder.
                let planned = match store.properties().make_entry_id(NodeId::from(message_nid)) {
                    Ok(entry_id) => run_contained(|| {
                        let message = store.open_message(&entry_id, None).ok()?;
                        Some(self.message(message.as_ref(), u64::from(message_nid)))
                    })
                    .flatten(),
                    Err(_) => None,
                };
                let message = match planned {
                    Some(message) => message,
                    None => self.unreadable_message(u64::from(message_nid)),
                };
                messages.push(message);
            }
        }
        if let Some(associated) = folder.associated_table() {
            for _ in associated.rows_matrix() {
                self.census.associated_items_skipped += 1;
            }
        }

        let mut folders = Vec::new();
        if let Some(hierarchy) = folder.hierarchy_table() {
            for row in hierarchy.rows_matrix() {
                hierarchy_rows += 1;
                if depth >= MAX_FOLDER_DEPTH {
                    // Not opened: a corrupt hierarchy must not recurse without bound. Counted.
                    self.census.open_errors += 1;
                    continue;
                }
                let node = NodeId::from(u32::from(row.id()));
                let entry_id = match store.properties().make_entry_id(node) {
                    Ok(entry_id) => entry_id,
                    Err(_) => {
                        self.census.open_errors += 1;
                        continue;
                    }
                };
                // Likewise for a subfolder: one that cannot be opened, or whose reading panics,
                // is counted and left out.
                let planned = run_contained(|| {
                    let child = store.open_folder(&entry_id).ok()?;
                    Some(self.folder(store, child.as_ref(), depth + 1))
                });
                match planned {
                    Some(Some(child)) => folders.push(child),
                    Some(None) | None => self.census.open_errors += 1,
                }
            }
        }

        // A search folder keeps its contents differently, so it is not compared.
        if !search_folder
            && folder_shortfall(
                stated_messages,
                has_subfolders,
                content_rows,
                hierarchy_rows,
            )
        {
            self.census.folder_count_shortfalls += 1;
        }

        SourceFolder {
            id: u64::from(nid),
            name,
            folders,
            messages,
        }
    }

    /// The placeholder for a message that cannot be opened: no subject, time, or attachments.
    /// The export writes it as a `failed` message.
    fn unreadable_message(&mut self, nid: u64) -> SourceMessage {
        self.census.unreadable_messages.insert(nid);
        SourceMessage {
            id: nid,
            subject: None,
            time: None,
            attachments: Vec::new(),
        }
    }

    fn message(&mut self, message: &dyn PstMessage, nid: u64) -> SourceMessage {
        let properties = message.properties();
        self.text.use_message_codepage(
            integer32(properties.get(PROP_MESSAGE_CODEPAGE)),
            integer32(properties.get(PROP_INTERNET_CODEPAGE)),
        );

        let subject = properties
            .get(PROP_SUBJECT)
            .and_then(|value| self.text.text(value))
            .map(|raw| {
                let (text, marker) = strip_subject_marker(&raw);
                if marker {
                    self.census.subject_markers_stripped += 1;
                }
                text.to_string()
            });
        let internet_id = properties
            .get(PROP_INTERNET_MESSAGE_ID)
            .and_then(|value| self.text.text(value));
        self.ids.note(internet_id.as_deref(), &mut self.census);
        if let Ok(class) = properties.message_class() {
            let is_note = class
                .get(..8)
                .is_some_and(|prefix| prefix.eq_ignore_ascii_case("IPM.Note"));
            if !is_note {
                self.census.non_mail_items += 1;
            }
        }

        SourceMessage {
            id: nid,
            subject,
            time: message_time(message),
            attachments: self.attachments(message, u32::try_from(nid).unwrap_or_default()),
        }
    }

    /// Asks the attachment object for its long name, when there is a reader and the row is a
    /// by-value attachment (the only kind the crate can read).
    fn ask_object(&mut self, nid: u32, node: NodeId, method: Option<i32>) -> NameFromObject {
        match (self.names.as_mut(), method) {
            (Some(names), Some(ATTACH_METHOD_BY_VALUE)) => names.long_name(nid, node),
            _ => NameFromObject::NotAsked,
        }
    }

    fn attachments(&mut self, message: &dyn PstMessage, nid: u32) -> Vec<SourceAttachment> {
        let Some(table_rc) = message.attachment_table() else {
            return Vec::new();
        };
        let table: &dyn TableContext = table_rc.as_ref();
        let context = table.context();
        let long_idx = column_index(context, PROP_ATTACH_LONG_FILENAME);
        let short_idx = column_index(context, PROP_ATTACH_FILENAME);
        let method_idx = column_index(context, PROP_ATTACH_METHOD);
        if long_idx.is_some() {
            self.census.attachment_tables_with_long_name_column += 1;
        }

        let mut attachments = Vec::new();
        for row in table.rows_matrix() {
            self.next_attachment_id += 1;
            let id = self.next_attachment_id;
            let Ok(values) = row.columns(context) else {
                self.census.attachment_row_read_errors += 1;
                attachments.push(SourceAttachment {
                    id,
                    name: None,
                    embedded: None,
                });
                continue;
            };
            let method = method_idx.and_then(|idx| read_i32_at(table, context, &values, idx));
            let table_long =
                long_idx.and_then(|idx| read_text_at(table, context, &values, idx, &mut self.text));
            let table_short = short_idx
                .and_then(|idx| read_text_at(table, context, &values, idx, &mut self.text));
            let node = NodeId::from(u32::from(row.id()));
            let (name, said) = pick_name(table_long, table_short, || {
                self.ask_object(nid, node, method)
            });
            match said {
                NameFromObject::Found(_) => self.census.attachment_names_from_object += 1,
                NameFromObject::NoLongName => {
                    self.census.attachment_names_object_without_long_name += 1;
                }
                NameFromObject::Unreadable => {
                    self.census.attachment_names_object_unreadable += 1;
                }
                NameFromObject::NotAsked => {}
            }
            if name.is_none() {
                self.census.attachments_without_name += 1;
            }
            if method == Some(ATTACH_METHOD_EMBEDDED_MESSAGE) {
                self.census.embedded_attachments_not_opened += 1;
            }
            attachments.push(SourceAttachment {
                id,
                name,
                embedded: None,
            });
        }
        attachments
    }
}

/// Whether a folder says it holds more than the walk was given: fewer contents rows than its
/// content count, or no hierarchy rows although it says it has subfolders.
fn folder_shortfall(
    stated_messages: Option<i32>,
    has_subfolders: Option<bool>,
    content_rows: usize,
    hierarchy_rows: usize,
) -> bool {
    let too_few_messages = stated_messages
        .and_then(|stated| usize::try_from(stated).ok())
        .is_some_and(|stated| stated > content_rows);
    too_few_messages || (has_subfolders == Some(true) && hierarchy_rows == 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_that_claims_more_than_it_gave_is_a_shortfall() {
        assert!(folder_shortfall(Some(3), None, 0, 0));
        assert!(folder_shortfall(Some(3), Some(false), 2, 0));
        assert!(folder_shortfall(None, Some(true), 0, 0));
        assert!(!folder_shortfall(Some(3), Some(true), 3, 1));
        // A count lower than the rows is a stale count, not a loss.
        assert!(!folder_shortfall(Some(1), Some(false), 2, 0));
        assert!(!folder_shortfall(None, None, 0, 0));
        assert!(!folder_shortfall(Some(-1), None, 0, 0));
    }
}
