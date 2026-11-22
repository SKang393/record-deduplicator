//! Read-only comparison of independent sheets against one verified queue.
use std::{
    collections::BTreeMap,
    ffi::OsStr,
    io::{self, BufRead, Write},
    path::Path,
};

use dedup_core::ris::ReviewQueue;
use sha2::{Digest, Sha256};

use super::decisions::{self, Decision, ResumedSheet};

fn load(
    path: &OsStr,
    queue: &ReviewQueue<'_>,
    manifest: &[String],
) -> Result<(String, ResumedSheet), String> {
    let text = decisions::read_sheet(path)?;
    let sheet = decisions::parse_comparison_sheet(&text, queue, manifest)?;
    super::reviewed::check_duplicate_sets(queue, &sheet.decisions)?;
    Ok((text, sheet))
}

fn representative(i: usize, choice: &Decision) -> Option<usize> {
    match choice {
        Decision::Keep(_) => Some(i),
        choice => choice.target(),
    }
}

fn groups(choices: &[Decision]) -> BTreeMap<usize, Vec<usize>> {
    let mut groups = BTreeMap::new();
    for (i, choice) in choices.iter().enumerate() {
        if let Some(target) = representative(i, choice) {
            groups.entry(target).or_insert_with(Vec::new).push(i);
        }
    }
    groups
}

// Compare each complete decided set once, without expanding it into pairs.
fn different_keepers(first: &[Decision], second: &[Decision]) -> Vec<bool> {
    let right = groups(second);
    let mut different = vec![false; first.len()];
    for (keeper, members) in groups(first) {
        let Some(other) = representative(keeper, &second[keeper]) else {
            continue;
        };
        if keeper != other && right.get(&other) == Some(&members) {
            for i in members {
                different[i] = true;
            }
        }
    }
    different
}

fn comparison(first: &Decision, second: &Decision, different_keeper: bool) -> &'static str {
    use Decision::{NotCandidate, Pending};
    match (first, second) {
        (NotCandidate, NotCandidate) => "outside-scope",
        (Pending, Pending) => "both-pending",
        (Pending, _) | (_, Pending) => "pending-vs-decided",
        _ if first == second => "exact-agreement",
        _ if different_keeper => "different-keeper",
        _ if first.target() == second.target() => "same-choice-different-evidence",
        _ if first.target().is_some() && second.target().is_some() => "different-target",
        _ => "keep-vs-remove",
    }
}

pub(super) enum View<'a> {
    FirstPass(Option<&'a mut dyn BufRead>),
    Audit(super::audit::Request<'a>),
}

fn report(
    out: &mut impl Write,
    queue: &ReviewQueue<'_>,
    manifest: &[String],
    first: &ResumedSheet,
    second: &ResumedSheet,
    digests: &[String; 2],
    audit: Option<&super::audit::Verified>,
) -> io::Result<()> {
    if let Some(audit) = audit {
        audit.write_header(out)?;
    }
    writeln!(
        out,
        "first_sheet_sha256\t{}\nsecond_sheet_sha256\t{}",
        digests[0], digests[1]
    )?;
    let mode = if first.metadata_hints.is_some() {
        "identifiers-and-metadata"
    } else {
        "identifiers"
    };
    writeln!(out, "review_mode\t{mode}")?;
    for source in manifest {
        writeln!(out, "{source}")?;
    }
    write!(
        out,
        "occurrence\toriginal_bytes\tcomparison\tfirst_action\tfirst_reason\tsecond_action\tsecond_reason"
    )?;
    if audit.is_some() {
        write!(out, "\tfinal_action\tfinal_reason\tfinal_record_matches")?;
    }
    writeln!(out)?;
    let different = different_keepers(&first.decisions, &second.decisions);
    let records = queue.sources.iter().flat_map(|s| &s.source.occurrences);
    for (i, (entry, record)) in queue.entries.iter().zip(records).enumerate() {
        let left = &first.decisions[i];
        let right = &second.decisions[i];
        write!(
            out,
            "{}:{}\t{}..{}\t{}\t{}\t{}\t{}\t{}",
            entry.label,
            entry.ordinal,
            record.bytes.start,
            record.bytes.end,
            comparison(left, right, different[i]),
            left.label(queue),
            left.mapping_rationale().map_or("", |(_, r)| r),
            right.label(queue),
            right.mapping_rationale().map_or("", |(_, r)| r)
        )?;
        if let Some(audit) = audit {
            audit.write_choice(out, queue, i, left, right)?;
        }
        writeln!(out)?;
    }
    out.flush()
}

pub(super) fn run(
    paths: [&OsStr; 2],
    queue: &ReviewQueue<'_>,
    manifest: &[String],
    recheck_sources: impl Fn() -> Result<(), String>,
    view: View<'_>,
) -> Result<(), String> {
    let canonical = |path: &OsStr| {
        Path::new(path)
            .canonicalize()
            .map_err(|e| format!("Cannot locate decision sheet: {e}"))
    };
    if canonical(paths[0])? == canonical(paths[1])? {
        return Err("Select two separate decision files.".into());
    }
    let (first_text, first) =
        load(paths[0], queue, manifest).map_err(|e| format!("First sheet: {e}"))?;
    let (second_text, second) =
        load(paths[1], queue, manifest).map_err(|e| format!("Second sheet: {e}"))?;
    if first.metadata_hints.is_some() != second.metadata_hints.is_some() {
        return Err(
            "Both sheets must use the same review mode (identifier-only or metadata-enabled)."
                .into(),
        );
    }
    let recheck = || -> Result<(), String> {
        recheck_sources()?;
        for (path, text) in paths.iter().zip([&first_text, &second_text]) {
            if decisions::read_sheet(path)? != *text {
                return Err("A decision sheet changed. Reopen the comparison.".into());
            }
        }
        Ok(())
    };
    let digests =
        [&first_text, &second_text].map(|s| format!("{:x}", Sha256::digest(s.as_bytes())));
    let (audit, guide) = match view {
        View::FirstPass(guide) => (None, guide),
        View::Audit(request) => (
            Some(request.verify(
                paths,
                &digests,
                queue,
                manifest,
                first.metadata_hints.is_some(),
            )?),
            None,
        ),
    };
    recheck()?;
    report(
        &mut io::BufWriter::new(io::stdout().lock()),
        queue,
        manifest,
        &first,
        &second,
        &digests,
        audit.as_ref(),
    )
    .map_err(|e| format!("Cannot write comparison: {e}"))?;
    if let Some(input) = guide {
        super::start::inspect_comparison(input, |a, b| {
            recheck()?;
            super::inspect::pair(
                queue,
                &first.decisions,
                Some(&second.decisions),
                a.as_ref(),
                b.as_ref(),
            )
            .map_err(|e| e.to_string())
        })?;
    }
    Ok(())
}
