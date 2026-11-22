//! Counterevidence for a proposed DOI-based removal. It does not create candidates.
use super::{Occurrence, Pagination, publication_year, title};
use crate::ris::ReportIdentifiers;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DoiRemovalConflict {
    ProtocolAndArticle,
    SeparatePages,
}

impl DoiRemovalConflict {
    pub fn description(self) -> &'static str {
        match self {
            Self::ProtocolAndArticle => {
                "One original identifies a protocol in its title and M3 work type. The other has article wording in M3 without a protocol title"
            }
            Self::SeparatePages => {
                "The originals occupy disjoint numeric page ranges in the same journal, year, volume and issue, and their abstracts differ"
            }
        }
    }

    pub fn pending_status(self) -> &'static str {
        match self {
            Self::ProtocolAndArticle => "pending-protocol-article",
            Self::SeparatePages => "pending-disjoint-pages",
        }
    }
}

#[derive(PartialEq)]
struct Issue<'a> {
    journal: String,
    year: u16,
    volume: &'a str,
    number: &'a str,
}

#[derive(PartialEq)]
struct Pages<'a> {
    issue: Issue<'a>,
    start: u64,
    end: u64,
}

#[derive(PartialEq)]
enum Role {
    Protocol { translated: Option<String> },
    Article { primary: String },
}

pub struct DoiRemovalEvidence<'a> {
    doi: Option<String>,
    pmid: Option<String>,
    role: Option<Role>,
    pages: Option<Pages<'a>>,
    abstract_text: Option<&'a str>,
}

fn mentions_protocol(value: &str) -> bool {
    value
        .split(|c: char| !c.is_alphanumeric())
        .any(|word| word.eq_ignore_ascii_case("protocol"))
}

impl<'a> Occurrence<'a> {
    fn report_role(&self) -> Option<Role> {
        let kind = self.scalar("M3")??;
        let primary = title(self)?;
        if self.protocol_or_results_work_type() == Some("protocol") && mentions_protocol(&primary) {
            let mut fields = self.fields.iter().filter(|f| f.tag == "TT");
            let translated = fields
                .next()
                .and_then(super::text)
                .filter(|_| fields.next().is_none());
            return Some(Role::Protocol { translated });
        }
        if !["article", "journal article", "results", "results article"]
            .iter()
            .any(|label| kind.eq_ignore_ascii_case(label))
            || mentions_protocol(&primary)
        {
            return None;
        }
        // An ambiguous or translated protocol title cannot establish the opposing role.
        if self
            .fields
            .iter()
            .filter(|f| f.tag == "TT")
            .any(|f| f.continued || mentions_protocol(f.first_line_value))
        {
            return None;
        }
        Some(Role::Article { primary })
    }

    fn numbered_pages(&self) -> Option<Pages<'_>> {
        let Pagination::Pages {
            start,
            end: Some(end),
            ..
        } = self.final_pagination()?
        else {
            return None;
        };
        let volume = self.scalar("VL")??;
        let number = self.scalar("IS")??;
        if ![volume, number]
            .iter()
            .all(|v| v.bytes().all(|b| b.is_ascii_digit()))
        {
            return None;
        }
        Some(Pages {
            issue: Issue {
                journal: self.journal()?,
                year: publication_year(self)?,
                volume,
                number,
            },
            start: start.parse().ok()?,
            end: end.parse().ok()?,
        })
    }

    pub fn doi_removal_evidence<'b>(&'b self, original: &'b str) -> DoiRemovalEvidence<'b> {
        let mut ids = ReportIdentifiers::default();
        ids.observe(self);
        DoiRemovalEvidence {
            doi: ids.doi.take_key(),
            pmid: ids.pmid.take_key(),
            role: self.report_role(),
            pages: self.numbered_pages(),
            abstract_text: self.abstract_text(original).ok(),
        }
    }
}

impl DoiRemovalEvidence<'_> {
    pub fn conflict_with(&self, other: &Self) -> Option<DoiRemovalConflict> {
        if self.doi.is_none()
            || self.doi != other.doi
            || (self.pmid.is_some() && other.pmid.is_some())
        {
            return None;
        }
        let opposing_roles = match (&self.role, &other.role) {
            (Some(Role::Protocol { translated }), Some(Role::Article { primary }))
            | (Some(Role::Article { primary }), Some(Role::Protocol { translated })) => {
                translated.as_ref() != Some(primary)
            }
            _ => false,
        };
        let pages = self.pages.as_ref().zip(other.pages.as_ref());
        let separate_pages =
            pages.is_some_and(|(a, b)| a.issue == b.issue && (a.end < b.start || b.end < a.start));
        if !opposing_roles && !separate_pages {
            return None;
        }
        let wording = compare_abstracts(self.abstract_text, other.abstract_text);
        if opposing_roles && !(pages.is_some_and(|(a, b)| a == b) && wording == Some(Wording::Same))
        {
            return Some(DoiRemovalConflict::ProtocolAndArticle);
        }
        (separate_pages && wording == Some(Wording::Different))
            .then_some(DoiRemovalConflict::SeparatePages)
    }
}

#[derive(PartialEq)]
enum Wording {
    Same,
    Different,
}

// Missing, short, and prefix-only abstracts cannot establish a difference.
fn compare_abstracts(left: Option<&str>, right: Option<&str>) -> Option<Wording> {
    fn words(text: &str) -> impl Iterator<Item = &str> + Clone {
        text.split(|c: char| !c.is_alphanumeric())
            .filter(|word| !word.is_empty())
    }
    let (mut a, mut b) = (words(left?), words(right?));
    a.clone().nth(7)?;
    b.clone().nth(7)?;
    loop {
        match (a.next(), b.next()) {
            (None, None) => return Some(Wording::Same),
            (Some(x), Some(y)) if !x.eq_ignore_ascii_case(y) => return Some(Wording::Different),
            (Some(_), Some(_)) => (),
            _ => return None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::DoiRemovalConflict;
    use crate::ris::parse;

    const ABSTRACT: &str = "Eight marked tiles were measured under a steady light";
    fn record(title: &str, kind: &str, pages: &str, abstract_text: &str, extra: &str) -> String {
        format!(
            "TY  - JOUR\nDO  - 10.0000/kiln\nTI  - {title}\nM3  - {kind}\nJO  - Fictional Quarterly\nVL  - 4\nIS  - 1\nPY  - 2020\nSP  - {pages}\nAB  - {abstract_text}\n{extra}ER  -\n"
        )
    }
    fn check(a: &str, b: &str, expected: Option<DoiRemovalConflict>) {
        let (x, y) = (parse(a).unwrap(), parse(b).unwrap());
        let left = x.occurrences[0].doi_removal_evidence(a);
        let right = y.occurrences[0].doi_removal_evidence(b);
        assert_eq!(left.conflict_with(&right), expected);
        assert_eq!(right.conflict_with(&left), expected);
    }

    #[test]
    fn protocol_wording_respects_report_corroboration() {
        let a = record("Kiln protocol", "Study Protocol", "20-28", ABSTRACT, "");
        let b = record(
            "Kiln series",
            "Article",
            "20-28",
            "Only the final report tabulates the cooling rates by tray",
            "",
        );
        check(&a, &b, Some(DoiRemovalConflict::ProtocolAndArticle));
        check(
            &a,
            &b.replace("Kiln series\n", "Kiln series\nTT  - Kiln protocol\n"),
            None,
        );
        check(&a.replace("ER  -", "TT  - Kiln series\nER  -"), &b, None);
        check(
            &a,
            &record("Kiln series", "Article", "20-28", ABSTRACT, ""),
            None,
        );
        check(
            &a,
            &record(
                "Kiln series",
                "Article",
                "20-28",
                &format!("{ABSTRACT} today"),
                "",
            ),
            Some(DoiRemovalConflict::ProtocolAndArticle),
        );
        let pmid = "UR  - https://pubmed.ncbi.nlm.nih.gov/900001/\nER  -";
        check(&a.replace("ER  -", pmid), &b.replace("ER  -", pmid), None);
    }

    #[test]
    fn disjoint_final_pages_need_an_identified_issue_and_distinct_abstract_wording() {
        let a = record("Kiln methods", "Article", "20-28", ABSTRACT, "");
        let b = record(
            "Kiln methods",
            "Article",
            "29-35",
            "After firing the trays were measured for a second time",
            "",
        );
        check(&a, &b, Some(DoiRemovalConflict::SeparatePages));
        for variant in [
            b.replace("29-35", "28-35"),
            b.replace("IS  - 1", "IS  - 2"),
            b.replace("29-35", "online first"),
            b.replace("29-35", "e259"),
            b.replace(
                "After firing the trays were measured for a second time",
                "Short text",
            ),
            b.replace(
                "After firing the trays were measured for a second time",
                "Eight marked tiles were measured under a steady",
            ),
        ] {
            check(&a, &variant, None);
        }
    }
}
