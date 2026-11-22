//! Create a new cumulative sheet after verifying the earlier named inputs.
use std::{collections::BTreeMap, fmt::Write as _, path::Path};

use dedup_core::{
    identifier_review::{Identifier, MAX_INPUT_BYTES},
    ris::{MetadataHint, ReviewQueue},
};
use sha2::{Digest, Sha256};

use super::{
    decisions::{self, Decision, ResumedSheet},
    reviewed,
};

// Each original has one fixed key per identifier kind and at most one exact
// metadata block. With every earlier source byte-verified and still present,
// these groups can only grow, become eligible or exceed the metadata bound.
// Equal sizes in each slot therefore preserve the editable memberships.
fn group_sizes(queue: &ReviewQueue<'_>, hints: &[MetadataHint]) -> Vec<[usize; 3]> {
    let mut sizes = vec![[0; 3]; queue.entries.len()];
    let mut record = |rows: &[usize], slot: usize| {
        for &row in rows {
            sizes[row - 1][slot] = rows.len();
        }
    };
    for group in &queue.review.groups {
        record(
            &group.rows,
            match group.shared {
                Identifier::Doi => 0,
                Identifier::Pmid => 1,
            },
        );
    }
    for hint in hints {
        if let MetadataHint::Inspect(rows) = hint {
            record(rows, 2);
        }
    }
    sizes
}

pub(super) struct Update {
    sheet: String,
    receipt: String,
    carried: usize,
}

pub(super) fn prepare(
    current: &ReviewQueue<'_>,
    manifest: &[String],
    earlier: &ReviewQueue<'_>,
    saved: &ResumedSheet,
    original_sheet: &str,
) -> Result<Update, String> {
    if current.sources.len() == earlier.sources.len() {
        return Err("An updated search needs at least one additional named export.".into());
    }
    reviewed::check_identifier_sets(earlier, &saved.decisions)?;
    let conflicts = reviewed::doi_removal_conflicts(earlier, &saved.decisions);
    let hints = saved
        .metadata_hints
        .as_ref()
        .map(|_| current.metadata_hints());
    let old_sizes = group_sizes(earlier, saved.metadata_hints.as_deref().unwrap_or_default());
    let sizes = group_sizes(current, hints.as_deref().unwrap_or_default());
    let by_key: BTreeMap<_, _> = current
        .entries
        .iter()
        .enumerate()
        .map(|(i, entry)| ((entry.label, entry.ordinal), i))
        .collect();
    let positions: Vec<_> = earlier
        .entries
        .iter()
        .map(|e| by_key[&(e.label, e.ordinal)])
        .collect();
    let unchanged = |i: usize| old_sizes[i] == sizes[positions[i]];
    let mut carried = BTreeMap::new();
    let mut details = String::from("occurrence\tearlier_decision\tresult\n");
    for (i, decision) in saved.decisions.iter().enumerate() {
        if matches!(decision, Decision::NotCandidate | Decision::Pending) {
            continue;
        }
        let entry = &earlier.entries[i];
        let action = decision.label(earlier);
        let status = if sizes[positions[i]] == [0; 3] {
            "outside-sheet"
        } else if let Some(reason) = conflicts.get(&i) {
            reason.pending_status()
        } else if !unchanged(i) || decision.target().is_some_and(|target| !unchanged(target)) {
            "pending-group-changed"
        } else {
            let choice = match decision {
                Decision::Keep(Some(reason)) => format!("keep-with-reason\t{reason}"),
                Decision::VerifiedMetadata { rationale, .. } => format!("{action}\t{rationale}"),
                _ => action.to_string(),
            };
            carried.insert(positions[i], choice);
            "carried"
        };
        writeln!(
            details,
            "{}:{}\t{action}\t{status}",
            entry.label, entry.ordinal
        )
        .unwrap();
    }
    let count = carried.len();
    let (sheet, _) = decisions::format_sheet(current, manifest, hints.as_deref(), |i| {
        carried.remove(&i).unwrap_or_else(|| "pending".into())
    });
    if sheet.len() > MAX_INPUT_BYTES {
        return Err("Updated decision sheet exceeds 16 MiB.".into());
    }
    let reopened = decisions::parse_sheet(&sheet, current, manifest)?;
    reviewed::check_duplicate_sets(current, &reopened.decisions)?;
    let receipt = format!(
        "earlier_sheet_sha256\t{:x}\ninitial_updated_sheet_sha256\t{:x}\n{details}",
        Sha256::digest(original_sheet.as_bytes()),
        Sha256::digest(sheet.as_bytes())
    );
    Ok(Update {
        sheet,
        receipt,
        carried: count,
    })
}

impl Update {
    pub(super) fn publish(
        self,
        directory: &Path,
        recheck: impl FnOnce() -> Result<(), String>,
    ) -> Result<(), String> {
        let error = |e| format!("Cannot create updated review: {e}");
        let staging = reviewed::stage_directory(directory).map_err(error)?;
        reviewed::write_file(&staging.path().join("choices.tsv"), &self.sheet).map_err(error)?;
        reviewed::write_file(&staging.path().join("carry-forward.tsv"), &self.receipt)
            .map_err(error)?;
        recheck()?;
        renamore::rename_exclusive(staging.path(), directory).map_err(error)?;
        let _ = staging.keep();
        eprintln!(
            "Created {} with {} carried decisions. See choices.tsv and carry-forward.tsv.",
            directory.display(),
            self.carried
        );
        Ok(())
    }
}
