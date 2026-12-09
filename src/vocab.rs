//! Every closed list of the archive format, in one place.
//!
//! These are the values that `metadata.json` and the root `folder.json` may carry and that a reader
//! may switch on. The registry in `docs/schema/archive-schema-1.md` (section 10) is the normative
//! text; the tests at the bottom read it and compare it with the code, for every list whose
//! values the code can enumerate (the export states, the statuses, the scope lists, the name
//! flags, the body sources, the loss reasons, and the RTF kinds). The other lists are compared by
//! the golden files of M4g-2.
//!
//! `PENDING` in the tests names the values that are new at `1.0` and that no code emits yet. It can
//! only shrink, and it must be empty when M4g ends.

/// `root.export_state` while an export is running (and if it was interrupted).
pub(crate) const EXPORT_STATE_IN_PROGRESS: &str = "in_progress";
/// `root.export_state` after an export finished.
pub(crate) const EXPORT_STATE_FINISHED: &str = "finished";

/// `status`: nothing in scope is missing and every normal output form was produced.
pub(crate) const STATUS_COMPLETE: &str = "complete";
/// `status`: something in scope was not captured, or a normal output form fell back.
pub(crate) const STATUS_PARTIAL: &str = "partial";

/// `root.scope.properties_not_preserved`: message properties that no export keeps.
pub(crate) const SCOPE_PROPERTIES_NOT_PRESERVED: &[&str] =
    &["raw_property_bag", "named_properties"];
/// `root.scope.items_not_exported` for a PST input; an `.msg` input has none.
pub(crate) const SCOPE_ITEMS_NOT_EXPORTED_PST: &[&str] =
    &["associated_items", "outside_ipm_subtree"];

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::body::{BodySource, LossReason};
    use crate::naming::NameFlag;
    use crate::rtf_deencap::RtfKind;

    /// Values that are new at `1.0` and that no code emits yet, as (list, value). Each must still
    /// be in the registry. Remove an entry when the code starts to emit the value.
    const PENDING: &[(&str, &str)] = &[
        ("status", "failed"),
        ("status_reasons[]", "message_unreadable"),
        ("status_reasons[]", "recipients_incomplete"),
        ("status_reasons[]", "body_form_unreadable"),
        ("attachments[].reason", "embedded_message_unsupported"),
    ];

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

    /// The values the code can emit, for the lists it can enumerate: (list name, labels).
    fn emitted() -> Vec<(&'static str, Vec<&'static str>)> {
        vec![
            (
                "root.export_state",
                vec![EXPORT_STATE_FINISHED, EXPORT_STATE_IN_PROGRESS],
            ),
            ("status", vec![STATUS_COMPLETE, STATUS_PARTIAL]),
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
        ]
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
}
