//! Read-only RIS source view. Spans are half-open byte offsets in the original
//! UTF-8 input, including its original line endings. No field is reserialized.

use crate::identifier_review::{
    Identifier, InputError, Issue, MAX_INPUT_BYTES, MAX_RECORDS, Review, Row, doi_key, pmid_key,
    review_rows,
};
use std::ops::Range;

mod queue;
mod triage;
pub use queue::{
    Disposition, MAX_SOURCES, NamedSource, QueueEntry, QueueError, ReviewQueue, review_sources,
    review_sources_with_limits, valid_source_label,
};
pub use triage::{
    CitationValue, DoiRemovalConflict, DoiRemovalEvidence, LocatorPairs, MAX_HINT_MEMBERS,
    MetadataHint, PublicationDetails,
};

pub const MAX_FIELDS: usize = 250_000;
/// Aggregate budgets for RIS review, including reviews with large original files.
pub const MAX_REVIEW_BYTES: usize = 48 * 1024 * 1024;
pub const MAX_REVIEW_FIELDS: usize = 750_000;

/// How much of the fixed review budget one original RIS file may consume.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SourceLimits {
    Standard,
    LargeOriginals,
}

impl SourceLimits {
    /// Maximum bytes available to the next file and the diagnostic for exceeding it.
    pub fn byte_budget(self, used: usize) -> (usize, InputError) {
        let remaining = MAX_REVIEW_BYTES.saturating_sub(used);
        if self == Self::Standard && MAX_INPUT_BYTES <= remaining {
            (MAX_INPUT_BYTES, InputError::ByteLimit)
        } else {
            (remaining, InputError::ReviewByteLimit)
        }
    }

    pub fn parse(self, input: &str) -> Result<Source<'_>, InputError> {
        parse_source(input, &mut ParseCounts::default(), self)
    }
}

#[derive(Default)]
struct ParseCounts {
    bytes: usize,
    records: usize,
    fields: usize,
}

#[derive(Debug)]
pub struct Field<'a> {
    pub tag: &'a str,
    pub first_line_value: &'a str,
    pub bytes: Range<usize>,
    pub continued: bool,
}

#[derive(Debug)]
pub struct Occurrence<'a> {
    pub bytes: Range<usize>,
    pub fields: Vec<Field<'a>>,
    pub has_type: bool,
    pub has_end: bool,
    pub malformed_lines: usize,
    /// First BOM-prefixed TY header found inside the file, in original bytes.
    pub embedded_header_byte: Option<usize>,
}

impl Occurrence<'_> {
    pub fn usable(&self) -> bool {
        self.has_type && self.has_end && self.malformed_lines == 0
    }

    /// A scalar DOI or URL field in a downstream importer may discard evidence.
    /// Repeated spellings also qualify. This checks field shape, not report identity.
    pub fn has_competing_identifier_fields(&self) -> bool {
        let mut dois = 0;
        let mut urls = 0;
        let mut identifier_url = false;
        for field in &self.fields {
            let id = projected(field);
            if matches!(id, Some(Projected::Doi(_))) {
                dois += 1;
            }
            if field.tag == "UR" {
                urls += 1;
                identifier_url |= id.is_some();
            }
        }
        dois > 1 || (urls > 1 && identifier_url)
    }

    /// Non-identifier metadata remains in the source, even when not interpreted.
    pub fn unmapped_fields(&self) -> usize {
        self.fields
            .iter()
            .filter(|f| f.tag != "TY" && f.tag != "ER" && projected(f).is_none())
            .count()
    }
}

#[derive(Debug)]
pub struct Source<'a> {
    pub original: &'a str,
    pub occurrences: Vec<Occurrence<'a>>,
}

fn tag(line: &str) -> Option<(&str, &str)> {
    let b = line.as_bytes();
    if b.len() < 5
        || !b[0].is_ascii_uppercase()
        || !(b[1].is_ascii_uppercase() || b[1].is_ascii_digit())
        || &b[2..5] != b"  -"
    {
        return None;
    }
    let tail = &line[5..];
    if !tail.is_empty() && !tail.starts_with([' ', '\t']) {
        return None;
    }
    Some((&line[..2], tail.trim_start_matches([' ', '\t'])))
}

fn embedded_header_byte(line: &str, start: usize) -> Option<usize> {
    line.match_indices('\u{feff}').find_map(|(index, bom)| {
        let byte = start + index;
        (byte != 0 && matches!(tag(&line[index + bom.len()..]), Some(("TY", _)))).then_some(byte)
    })
}

/// A nonblank fragment outside TY/ER gets an ordinal instead of disappearing.
/// A new TY ends an unterminated occurrence; its fields never leak into the next.
pub fn parse(input: &str) -> Result<Source<'_>, InputError> {
    SourceLimits::Standard.parse(input)
}

fn parse_source<'a>(
    input: &'a str,
    counts: &mut ParseCounts,
    limits: SourceLimits,
) -> Result<Source<'a>, InputError> {
    let (remaining, error) = limits.byte_budget(counts.bytes);
    if input.len() > remaining {
        return Err(error);
    }
    counts.bytes += input.len();
    parse_records(input, counts, limits)
}

/// LF-normalized reviewed output may gain one final newline per original file.
pub const MAX_REVIEWED_BYTES: usize = MAX_REVIEW_BYTES + MAX_SOURCES;

/// Parse an exported LF-normalized RIS under the aggregate field and record limits.
pub fn parse_reviewed(input: &str) -> Result<Source<'_>, InputError> {
    if input.len() > MAX_REVIEWED_BYTES {
        return Err(InputError::ReviewByteLimit);
    }
    parse_records(
        input,
        &mut ParseCounts::default(),
        SourceLimits::LargeOriginals,
    )
}

fn parse_records<'a>(
    input: &'a str,
    counts: &mut ParseCounts,
    limits: SourceLimits,
) -> Result<Source<'a>, InputError> {
    let source_field_limit = counts.fields + MAX_FIELDS;
    let mut records = Vec::new();
    let mut current: Option<Occurrence<'_>> = None;
    let mut offset = 0;
    let mut can_continue = false;
    let mut lines = input.split_inclusive(['\r', '\n']).peekable();
    while let Some(raw) = lines.next() {
        let mut end = offset + raw.len();
        // Count both bytes of a CRLF terminator in this line's source span.
        if raw.ends_with('\r') && lines.next_if_eq(&"\n").is_some() {
            end += 1;
        }
        let line = raw.trim_end_matches(['\r', '\n']);
        let body = if offset == 0 {
            line.strip_prefix('\u{feff}').unwrap_or(line)
        } else {
            line
        };
        let parsed = tag(body);
        let starts = matches!(parsed, Some(("TY", _)));
        if starts {
            records.extend(current.take());
        }
        if current.is_none() && (parsed.is_some() || !body.trim_matches([' ', '\t']).is_empty()) {
            if counts.records >= MAX_RECORDS {
                return Err(InputError::RecordLimit);
            }
            counts.records += 1;
            current = Some(Occurrence {
                bytes: offset..end,
                fields: Vec::new(),
                has_type: starts,
                has_end: false,
                malformed_lines: 0,
                embedded_header_byte: None,
            });
            can_continue = false;
        }
        if let Some(rec) = current.as_mut() {
            rec.bytes.end = end;
            let header = embedded_header_byte(line, offset);
            rec.embedded_header_byte = rec.embedded_header_byte.or(header);
            if header.is_some() || body.bytes().any(|b| b.is_ascii_control() && b != b'\t') {
                rec.malformed_lines += 1;
                can_continue = false;
                offset = end;
                continue;
            }
            match parsed {
                Some((key, value)) => {
                    counts.fields += 1;
                    if limits == SourceLimits::Standard && counts.fields > source_field_limit {
                        return Err(InputError::FieldLimit);
                    }
                    if counts.fields > MAX_REVIEW_FIELDS {
                        return Err(InputError::ReviewFieldLimit);
                    }
                    if (key == "TY" && value.trim().is_empty())
                        || (key == "ER" && !value.trim().is_empty())
                    {
                        rec.malformed_lines += 1;
                    }
                    rec.fields.push(Field {
                        tag: key,
                        first_line_value: value,
                        bytes: offset..end,
                        continued: false,
                    });
                    can_continue = true;
                    if key == "ER" {
                        rec.has_end = true;
                        records.push(current.take().expect("active occurrence"));
                        can_continue = false;
                    }
                }
                None if body.trim_matches([' ', '\t']).is_empty() => {
                    if let Some(last) = rec.fields.last_mut().filter(|_| can_continue) {
                        last.bytes.end = end;
                    }
                }
                None if can_continue
                    && body.starts_with([' ', '\t'])
                    && tag(body.trim_start()).is_none() =>
                {
                    let field = rec.fields.last_mut().expect("active field");
                    field.continued = true;
                    field.bytes.end = end;
                    if field.tag == "TY" {
                        rec.malformed_lines += 1;
                    }
                }
                None => {
                    rec.malformed_lines += 1;
                    can_continue = false;
                }
            }
        }
        offset = end;
    }
    if let Some(prev) = current {
        records.push(prev);
    }
    Ok(Source {
        original: input,
        occurrences: records,
    })
}

enum Projected<'a> {
    Doi(&'a str),
    Pmid(&'a str),
}
fn after_ascii_prefix<'a>(value: &'a str, prefix: &str) -> Option<&'a str> {
    value
        .get(..prefix.len())
        .filter(|part| part.eq_ignore_ascii_case(prefix))?;
    Some(&value[prefix.len()..])
}
fn projected<'a>(field: &Field<'a>) -> Option<Projected<'a>> {
    let v = field.first_line_value.trim();
    match field.tag {
        "DO" => Some(Projected::Doi(v)),
        "UR" => {
            for prefix in [
                "https://pubmed.ncbi.nlm.nih.gov/",
                "http://pubmed.ncbi.nlm.nih.gov/",
            ] {
                if let Some(path) = after_ascii_prefix(v, prefix) {
                    return Some(Projected::Pmid(path.strip_suffix('/').unwrap_or(path)));
                }
            }
            for prefix in [
                "https://doi.org/",
                "http://doi.org/",
                "https://dx.doi.org/",
                "http://dx.doi.org/",
            ] {
                if after_ascii_prefix(v, prefix).is_some() {
                    return Some(Projected::Doi(v));
                }
            }
            None
        }
        _ => None,
    }
}

#[derive(Default)]
struct Values {
    key: Option<String>,
    had_field: bool,
    unsupported: bool,
    conflict: bool,
}
impl Values {
    fn add(&mut self, key: Option<String>) {
        self.had_field = true;
        match key {
            None => self.unsupported = true,
            Some(value) => match self.key.as_ref() {
                None => self.key = Some(value),
                Some(prev) if prev != &value => self.conflict = true,
                _ => {}
            },
        }
    }
    fn take_key(&mut self) -> Option<String> {
        if self.unsupported || self.conflict {
            None
        } else {
            self.key.take()
        }
    }
}

/// Full identifier evidence across occurrences proposed to represent a single report.
/// Missing or unsupported fields cannot erase a disagreement between supported values.
#[derive(Default)]
pub struct ReportIdentifiers {
    doi: Values,
    pmid: Values,
}

impl ReportIdentifiers {
    pub fn observe(&mut self, rec: &Occurrence<'_>) {
        if !rec.usable() {
            return;
        }
        for field in &rec.fields {
            match projected(field) {
                Some(Projected::Doi(raw)) => {
                    self.doi
                        .add(if field.continued { None } else { doi_key(raw) });
                }
                Some(Projected::Pmid(raw)) => {
                    self.pmid
                        .add(if field.continued { None } else { pmid_key(raw) });
                }
                None => {}
            }
        }
    }

    pub fn conflict(&self) -> Option<Identifier> {
        if self.doi.conflict {
            Some(Identifier::Doi)
        } else if self.pmid.conflict {
            Some(Identifier::Pmid)
        } else {
            None
        }
    }
}

impl Source<'_> {
    /// Skip ambiguous namespaces and withhold all evidence from structurally
    /// damaged occurrences. Every occurrence still enters reconciliation.
    pub fn review(&self) -> Review {
        let mut rows = Vec::with_capacity(self.occurrences.len());
        let mut issues = Vec::new();
        self.append_rows(&mut rows, &mut issues);
        review_rows(&rows, issues)
    }

    fn append_rows(&self, rows: &mut Vec<Row>, issues: &mut Vec<(usize, Issue)>) {
        for rec in &self.occurrences {
            let mut row = Row::default();
            if rec.usable() {
                let mut identifiers = ReportIdentifiers::default();
                identifiers.observe(rec);
                let ReportIdentifiers {
                    doi: mut d,
                    pmid: mut p,
                } = identifiers;
                let ordinal = rows.len() + 1;
                if d.unsupported {
                    issues.push((ordinal, Issue::UnsupportedDoi));
                }
                if p.unsupported {
                    issues.push((ordinal, Issue::UnsupportedPmid));
                }
                if d.conflict {
                    issues.push((ordinal, Issue::ConflictingDoi));
                }
                if p.conflict {
                    issues.push((ordinal, Issue::ConflictingPmid));
                }
                if !d.had_field && !p.had_field {
                    issues.push((ordinal, Issue::NoIdentifiers));
                }
                row.doi_conflict = d.conflict;
                row.pmid_conflict = p.conflict;
                row.doi = d.take_key();
                row.pmid = p.take_key();
            }
            rows.push(row);
        }
    }
}
