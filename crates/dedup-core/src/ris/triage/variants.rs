//! Direct inspection leads only. These pairs never define sheet membership.
use super::{
    Occurrence, Pagination, PublicationLocator, ReviewQueue, publication_year, text, title,
};
use crate::ris::{Disposition, ReportIdentifiers};
use std::collections::BTreeMap;

const MIN_WORDS: usize = 5;
const MAX_BLOCK: usize = 4;
const MIN_ABSTRACT_WORDS: usize = 8;

fn words(title: &str) -> impl Iterator<Item = &str> {
    title
        .split(|c: char| {
            c.is_whitespace() || matches!(c, '.' | ',' | ':' | ';' | '-' | '–' | '—' | '(' | ')')
        })
        .filter(|word| !word.is_empty())
}

fn title_key(title: &str) -> Option<String> {
    let mut key = String::new();
    let mut count = 0;
    for word in words(title) {
        if count > 0 {
            key.push(' ');
        }
        key.push_str(word);
        count += 1;
    }
    (count >= MIN_WORDS).then_some(key)
}

fn without_subtitle(title: &str) -> Option<String> {
    // Strip one explicit trailing segment. Comparing only complete titles to
    // stems keeps "…: protocol" and "…: results" from matching each other.
    let (stem, suffix) = [": ", " — ", " – ", " - ", " ("]
        .into_iter()
        .filter(|&separator| separator != " (" || title.ends_with(')'))
        .filter_map(|separator| title.rsplit_once(separator))
        .max_by_key(|(stem, _)| stem.len())?;
    if (1..=8).contains(&words(suffix).take(9).count()) {
        title_key(stem)
    } else {
        None
    }
}

fn first_family(record: &Occurrence<'_>) -> Option<String> {
    let field = record
        .fields
        .iter()
        .find(|f| matches!(f.tag, "AU" | "A1"))?;
    let author = text(field)?;
    let family = author.split_once(',')?.0.trim();
    (!family.is_empty()).then(|| family.to_owned())
}

#[derive(Clone, Copy)]
struct Member<'a> {
    row: usize,
    record: &'a Occurrence<'a>,
    source: &'a str,
    full_title: bool,
}

fn matching_abstracts(a: &Member<'_>, b: &Member<'_>) -> bool {
    let (Ok(left), Ok(right)) = (
        a.record.abstract_text(a.source),
        b.record.abstract_text(b.source),
    ) else {
        return false;
    };
    // Avoid treating short database status text as report-level corroboration.
    let words = left.split_whitespace();
    words.clone().nth(MIN_ABSTRACT_WORDS - 1).is_some() && words.eq(right.split_whitespace())
}

#[derive(Default)]
struct LocationBlock<'a> {
    titles: BTreeMap<String, TitleBlock<'a>>,
    // A third occurrence disqualifies the location from translated-title comparison.
    members: Vec<Member<'a>>,
}

impl Occurrence<'_> {
    /// True when the explicit TT on at least one side names the other primary title.
    /// Every supplied TT must be singular, readable and agree in that direction.
    pub fn translated_title_corresponds(&self, other: &Self) -> bool {
        if !self
            .fields
            .iter()
            .chain(&other.fields)
            .any(|f| f.tag == "TT")
        {
            return false;
        }
        let (Some(left), Some(right)) = (title(self), title(other)) else {
            return false;
        };
        if left == right {
            return false;
        }
        for (record, expected) in [(self, right), (other, left)] {
            let mut translations = record.fields.iter().filter(|f| f.tag == "TT");
            if let Some(field) = translations.next() {
                if translations.next().is_some() || text(field) != Some(expected) {
                    return false;
                }
            }
        }
        true
    }

    // This exporter-specific locator is used only for inspection across field types.
    fn scopus_article_locator(&self) -> Option<PublicationLocator> {
        if self.fields.iter().any(|f| matches!(f.tag, "SP" | "EP"))
            || !self.scalar("DB")??.eq_ignore_ascii_case("Scopus")
        {
            return None;
        }
        let article = self.scalar("C7")??.to_ascii_lowercase();
        let digits = article.strip_prefix('e').unwrap_or(&article);
        if digits.len() < 5 || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        self.locator_with_pagination(Pagination::ArticleNumber(article))
    }
}

#[derive(Default)]
struct TitleBlock<'a> {
    standard: Vec<Member<'a>>,
    scopus_articles: Vec<Member<'a>>,
}

/// Direct one-based queue rows, separated by the evidence supporting inspection.
#[derive(Default)]
pub struct LocatorPairs {
    pub title_variants: Vec<[usize; 2]>,
    pub complementary_ids: Vec<[usize; 2]>,
    pub author_initials: Vec<[usize; 2]>,
    pub translated_titles: Vec<[usize; 2]>,
}

impl ReviewQueue<'_> {
    pub fn variant_title_pairs(&self) -> Vec<[usize; 2]> {
        if self.entries.iter().all(|entry| entry.has_usable_identifier) {
            return Vec::new();
        }
        self.locator_pairs().title_variants
    }

    fn complementary_id_pair(&self, a: &Member<'_>, b: &Member<'_>) -> bool {
        let left = &self.entries[a.row - 1];
        let right = &self.entries[b.row - 1];
        if !a.full_title
            || !b.full_title
            || left.label == right.label
            || left.disposition != Disposition::Retained
            || right.disposition != Disposition::Retained
            || title(a.record) != title(b.record)
        {
            return false;
        }
        let Some(authors) = a.record.authors() else {
            return false;
        };
        if b.record.authors().as_ref() != Some(&authors) {
            return false;
        }
        // Retained entries have neither an identifier issue nor a shared-ID group.
        // Thus two supported namespaces without disagreement must be split across the rows.
        let mut ids = ReportIdentifiers::default();
        ids.observe(a.record);
        ids.observe(b.record);
        ids.conflict().is_none() && ids.doi.key.is_some() && ids.pmid.key.is_some()
    }

    fn author_initial_pair(&self, a: &Member<'_>, b: &Member<'_>) -> bool {
        let left = &self.entries[a.row - 1];
        let right = &self.entries[b.row - 1];
        if !a.full_title
            || !b.full_title
            || left.label == right.label
            || left.disposition == Disposition::ReviewCandidate
            || right.disposition == Disposition::ReviewCandidate
            || title(a.record) != title(b.record)
            || !a.record.authors_match_by_initials(b.record)
        {
            return false;
        }
        let mut ids = ReportIdentifiers::default();
        ids.observe(a.record);
        ids.observe(b.record);
        if ids.conflict().is_some() || ids.doi.unsupported || ids.pmid.unsupported {
            return false;
        }
        matching_abstracts(a, b)
    }

    fn translated_title_pair(&self, a: &Member<'_>, b: &Member<'_>) -> bool {
        let left = &self.entries[a.row - 1];
        let right = &self.entries[b.row - 1];
        if left.label == right.label
            || left.disposition == Disposition::ReviewCandidate
            || right.disposition == Disposition::ReviewCandidate
            || !a.record.translated_title_corresponds(b.record)
        {
            return false;
        }
        let Some(authors) = a.record.authors() else {
            return false;
        };
        let mut ids = ReportIdentifiers::default();
        ids.observe(a.record);
        ids.observe(b.record);
        b.record.authors() == Some(authors)
            && ids.conflict().is_none()
            && !ids.doi.unsupported
            && !ids.pmid.unsupported
            && matching_abstracts(a, b)
    }

    /// Index a complete title and at most one explicit subtitle omission.
    /// A fifth paginated member withholds that key. C7 leads require one
    /// member of each kind. Never compare two omissions.
    pub fn locator_pairs(&self) -> LocatorPairs {
        let mut pairs = LocatorPairs::default();
        if self.sources.len() < 2 {
            return pairs;
        }
        let mut locations = BTreeMap::new();
        let records = self.sources.iter().flat_map(|s| {
            s.source
                .occurrences
                .iter()
                .map(|rec| (rec, s.source.original))
        });
        for (index, (record, source)) in records.enumerate() {
            if !record.usable() {
                continue;
            }
            let (Some(year), Some(kind)) = (
                publication_year(record),
                record.fields.first().and_then(text),
            ) else {
                continue;
            };
            let (locator, from_c7) = if let Some(locator) = record.publication_locator() {
                (locator, false)
            } else if let Some(locator) = record.scopus_article_locator() {
                (locator, true)
            } else {
                continue;
            };
            let location: &mut LocationBlock = locations.entry((locator, year, kind)).or_default();
            let member = Member {
                row: index + 1,
                record,
                source,
                full_title: true,
            };
            if location.members.len() < 3 {
                location.members.push(member);
            }
            let Some(title) = title(record) else { continue };
            let titles = &mut location.titles;
            for (form, full_title) in [(title_key(&title), true), (without_subtitle(&title), false)]
            {
                let Some(form) = form else { continue };
                if from_c7 && !full_title {
                    continue;
                }
                let block = titles.entry(form).or_default();
                // Keep separate caps so a C7 row cannot crowd out an ordinary lead.
                let (members, limit) = if from_c7 {
                    (&mut block.scopus_articles, 1)
                } else {
                    (&mut block.standard, MAX_BLOCK)
                };
                if members.len() <= limit {
                    members.push(Member {
                        full_title,
                        ..member
                    });
                }
            }
        }

        for location in locations.values() {
            if let [a, b] = location.members.as_slice() {
                // C7 is exporter-specific; this lead requires both original SP/EP locators.
                if self.translated_title_pair(a, b)
                    && a.record.publication_locator().is_some()
                    && b.record.publication_locator().is_some()
                {
                    pairs.translated_titles.push([a.row, b.row]);
                }
            }
        }
        for block in locations
            .into_values()
            .flat_map(|location| location.titles.into_values())
        {
            if let ([a], [b]) = (block.scopus_articles.as_slice(), block.standard.as_slice()) {
                if !b.record.fields.iter().any(|f| f.tag == "C7")
                    && self.complementary_id_pair(a, b)
                {
                    pairs
                        .complementary_ids
                        .push([a.row.min(b.row), a.row.max(b.row)]);
                }
            }
            let block_has_no_c7 = block.scopus_articles.is_empty();
            let block = block.standard;
            if !(2..=MAX_BLOCK).contains(&block.len()) {
                continue;
            }
            if let [a, b] = block.as_slice() {
                if block_has_no_c7 && self.author_initial_pair(a, b) {
                    pairs.author_initials.push([a.row, b.row]);
                }
                if self.complementary_id_pair(a, b) {
                    pairs.complementary_ids.push([a.row, b.row]);
                }
            }
            for (i, a) in block.iter().enumerate() {
                for b in &block[i + 1..] {
                    let left = &self.entries[a.row - 1];
                    let right = &self.entries[b.row - 1];
                    if (!a.full_title && !b.full_title)
                        || left.label == right.label
                        || (left.has_usable_identifier && right.has_usable_identifier)
                        || (a.full_title && b.full_title && title(a.record) == title(b.record))
                    {
                        continue;
                    }
                    if matches!((first_family(a.record), first_family(b.record)), (Some(l), Some(r)) if l != r)
                    {
                        continue;
                    }
                    let mut ids = ReportIdentifiers::default();
                    ids.observe(a.record);
                    ids.observe(b.record);
                    if ids.conflict().is_none() {
                        pairs.title_variants.push([a.row, b.row]);
                    }
                }
            }
        }
        pairs.translated_titles.sort_unstable();
        pairs.title_variants.sort_unstable();
        pairs.complementary_ids.sort_unstable();
        pairs.author_initials.sort_unstable();
        pairs
    }
}
