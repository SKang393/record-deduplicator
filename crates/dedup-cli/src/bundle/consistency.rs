//! Checks a recipient can make using the reviewed records and the claimed source ranges.
use crate::{mapping, reconciliation, reviewed};
use dedup_core::{
    identifier_review::MAX_RECORDS,
    ris::{self, Occurrence},
};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, ops::Range, str::SplitTerminator};

const BAD_RANGE: &str =
    "Invalid or overlapping source range in mapping.tsv. Obtain the original mapping.";
fn number(value: &str) -> Option<usize> {
    let n: usize = value.parse().ok()?;
    (n.to_string() == value).then_some(n)
}
fn range(detail: &str) -> Option<(Range<usize>, usize)> {
    let (span, output) = detail.strip_prefix("bytes=")?.split_once(";output=")?;
    let (start, end) = span.split_once("..")?;
    Some((number(start)?..number(end)?, number(output)?))
}

struct Sources<'a>(BTreeMap<&'a str, (usize, usize)>);
impl<'a> Sources<'a> {
    fn from_mapping(text: &'a str) -> Result<Self, String> {
        let mut sources = BTreeMap::new();
        let mut total_bytes: usize = 0;
        let mut total_records: usize = 0;
        for line in text.lines().filter_map(|l| l.strip_prefix("input\tris\t")) {
            let (label, identity) = line.split_once('\t').ok_or(mapping::INVALID)?;
            let (bytes, rest) = identity
                .strip_prefix("bytes=")
                .and_then(|s| s.split_once(";occurrences="))
                .ok_or(mapping::INVALID)?;
            let (count, digest) = rest.split_once(";sha256=").ok_or(mapping::INVALID)?;
            let bytes = number(bytes).ok_or(mapping::INVALID)?;
            let count = number(count).ok_or(mapping::INVALID)?;
            total_bytes = total_bytes.checked_add(bytes).ok_or(mapping::INVALID)?;
            total_records = total_records.checked_add(count).ok_or(mapping::INVALID)?;
            if !ris::valid_source_label(label)
                || digest.len() != 64
                || !digest.bytes().all(|b| b.is_ascii_hexdigit())
                || total_bytes > ris::MAX_REVIEW_BYTES
                || total_records > MAX_RECORDS
                || sources.insert(label, (bytes, 0)).is_some()
            {
                return Err(mapping::INVALID.into());
            }
        }
        Ok(Self(sources))
    }
    fn advance(&mut self, key: &str, span: &Range<usize>) -> Result<(), String> {
        let (label, _) = key.split_once(':').ok_or(mapping::INVALID)?;
        let (size, last) = self.0.get_mut(label).ok_or(mapping::INVALID)?;
        if span.start < *last || span.start >= span.end || span.end > *size {
            return Err(BAD_RANGE.into());
        }
        *last = span.end;
        Ok(())
    }
}

// An original newline can be LF, CR or CRLF. Compare the escaped spelling of
// every other byte literally, including backslashes that look like escapes.
fn original_length(mut escaped: &str, normalized: &str) -> Option<usize> {
    let mut len = normalized.len();
    let mut scratch = String::new();
    for line in normalized.split_inclusive('\n') {
        scratch.clear();
        reviewed::escape_field(&mut scratch, line.trim_end_matches('\n'));
        escaped = escaped.strip_prefix(&scratch)?;
        if line.ends_with('\n') {
            if let Some(rest) = escaped.strip_prefix(r"\r\n") {
                len += 1;
                escaped = rest;
            } else {
                escaped = escaped
                    .strip_prefix(r"\n")
                    .or_else(|| escaped.strip_prefix(r"\r"))?;
            }
        }
    }
    escaped.is_empty().then_some(len)
}

fn max_original_len(normalized: &str, may_have_bom: bool) -> usize {
    normalized.len()
        + normalized.bytes().filter(|&b| b == b'\n').count()
        + if may_have_bom { 3 } else { 0 }
}

struct Warnings<'a> {
    rows: Option<SplitTerminator<'a, char>>,
    seen: bool,
}
impl<'a> Warnings<'a> {
    fn new(text: Option<&'a str>) -> Result<Self, String> {
        let mut rows = None;
        if let Some(table) = text {
            let mut lines = table.split_terminator('\n');
            if !table.ends_with('\n')
                || lines.next()
                    != Some("output\toccurrence\tfield_start\tfield_end\toriginal_field")
            {
                return Err("Invalid identifier-warnings.tsv header or incomplete row. Recopy the warning file.".into());
            }
            rows = Some(lines);
        }
        Ok(Self { rows, seen: false })
    }

    fn check_record(
        &mut self,
        output: usize,
        key: &str,
        span: &Range<usize>,
        record: &Occurrence<'_>,
        ris: &str,
    ) -> Result<(), String> {
        if !record.has_competing_identifier_fields() {
            return Ok(());
        }
        self.seen = true;
        let rows = self.rows.as_mut().ok_or_else(|| {
            format!("Missing identifier-warnings.tsv for retained {key} at output {output}. Re-export from the originals.")
        })?;
        let wrong = || {
            format!(
                "identifier-warnings.tsv disagrees with {key} at output {output}. Compare the original fields or reproduce the export."
            )
        };
        let mut prev_raw = span.start;
        let mut prev_reviewed = record.bytes.start;
        for field in record
            .fields
            .iter()
            .filter(|f| matches!(f.tag, "DO" | "UR"))
        {
            let mut cols = rows.next().ok_or_else(wrong)?.splitn(5, '\t');
            if cols.next().and_then(number) != Some(output) || cols.next() != Some(key) {
                return Err(wrong());
            }
            let a = cols.next().and_then(number).ok_or_else(wrong)?;
            let b = cols.next().and_then(number).ok_or_else(wrong)?;
            let length = original_length(cols.next().ok_or_else(wrong)?, &ris[field.bytes.clone()])
                .ok_or_else(wrong)?;
            let gap = &ris[prev_reviewed..field.bytes.start];
            let delta = a.checked_sub(prev_raw).ok_or_else(wrong)?;
            if b.checked_sub(a) != Some(length)
                || b > span.end
                || delta < gap.len()
                || delta > max_original_len(gap, prev_raw == 0)
            {
                return Err(wrong());
            }
            prev_reviewed = field.bytes.end;
            prev_raw = b;
        }
        let tail = &ris[prev_reviewed..record.bytes.end];
        let remaining = span.end - prev_raw;
        if remaining < tail.len().saturating_sub(1) || remaining > max_original_len(tail, false) {
            return Err(wrong());
        }
        Ok(())
    }
    fn finish(&mut self) -> Result<(), String> {
        if self
            .rows
            .as_mut()
            .is_some_and(|r| !self.seen || r.next().is_some())
        {
            return Err("Unexpected identifier-warnings.tsv or extra warning rows. Check the retained output and occurrence keys.".into());
        }
        Ok(())
    }
}

pub(super) fn check(files: &BTreeMap<&str, String>) -> Result<(), String> {
    let map = &files["mapping.tsv"];
    let ris = &files["reviewed.ris"];
    mapping::check_header(map)?;
    let (len, hash) = mapping::output_fingerprint(map)?;
    if len != ris.len() as u64
        || !format!("{:x}", Sha256::digest(ris.as_bytes())).eq_ignore_ascii_case(hash)
    {
        return Err("reviewed.ris differs from its fingerprint in mapping.tsv.".into());
    }
    reconciliation::check(map, &files["reconciliation.tsv"])?;
    let mut sources = Sources::from_mapping(map)?;
    let mut companion = files.get("asreview.ris").map(String::as_str);
    match (companion, files.get("asreview.sha256")) {
        (Some(copy), Some(receipt))
            if *receipt
                == format!(
                    "{:x} *reviewed.ris\n{:x} *asreview.ris\n",
                    Sha256::digest(ris.as_bytes()),
                    Sha256::digest(copy.as_bytes())
                ) => {}
        (None, None) => {}
        _ => return Err(
            "asreview.ris and asreview.sha256 must be present together and match both RIS files."
                .into(),
        ),
    }
    let reviewed = ris::parse_reviewed(ris)
        .map_err(|e| format!("Invalid reviewed.ris: {}", crate::input_error(e)))?;
    let mut records = reviewed.occurrences.iter();
    let mut warnings = Warnings::new(files.get("identifier-warnings.tsv").map(String::as_str))?;
    let mut keepers = BTreeMap::new();
    let mut copies = Vec::new();
    let mut ordinal = 0;
    let mut position = 0;
    for row in map.lines().filter_map(|l| l.strip_prefix("map\t")) {
        let (action, rest) = row.split_once('\t').ok_or(mapping::INVALID)?;
        let (key, detail) = rest.split_once('\t').ok_or(mapping::INVALID)?;
        let (span, output) = range(detail).ok_or(BAD_RANGE)?;
        sources.advance(key, &span)?;
        if let Some((_, target)) = action.split_once('=') {
            copies.push((key, target, output));
            continue;
        }
        ordinal += 1;
        let record = records
            .next()
            .ok_or("Fewer reviewed RIS records than retained mapping rows.")?;
        let raw = &ris[record.bytes.clone()];
        if !record.usable()
            || position != record.bytes.start
            || !raw.ends_with('\n')
            || raw.contains('\r')
            || raw.starts_with('\u{feff}')
            || ordinal != output
            || span.len() < raw.len().saturating_sub(1)
            || span.len() > max_original_len(raw, span.start == 0)
        {
            return Err(format!(
                "Retained mapping row {key} disagrees with reviewed.ris at output {ordinal}."
            ));
        }
        position = record.bytes.end;
        if action == "keep" {
            keepers.insert(key, output);
        }
        warnings.check_record(output, key, &span, record, ris)?;
        if let Some(copy) = companion {
            let normalized = reviewed::asreview_record(raw, record)
                .map_err(|kind| format!("Incompatible {kind} fields at {key} for asreview.ris."))?;
            companion = Some(
                copy.strip_prefix(&normalized)
                    .ok_or_else(|| format!("asreview.ris differs at output {output} ({key})."))?,
            );
        }
    }
    if records.next().is_some() || position != ris.len() || companion.is_some_and(|s| !s.is_empty())
    {
        return Err("Extra RIS content beyond retained mapping rows.".into());
    }
    for (key, target, output) in copies {
        if keepers.get(target) != Some(&output) {
            return Err(format!(
                "Copy {key} does not reference a kept target at output {output} in mapping.tsv."
            ));
        }
    }
    warnings.finish()
}
