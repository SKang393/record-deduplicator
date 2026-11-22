use dedup_core::identifier_review::{InputError, Issue, MAX_RECORDS};
use dedup_core::ris::{
    Disposition::*, MAX_REVIEW_BYTES, MAX_REVIEW_FIELDS, MAX_SOURCES, QueueError, review_sources,
    valid_source_label,
};

#[test]
fn scopus_article_numbers_supply_only_direct_cross_field_inspection_leads() {
    let record = |fields: &str| {
        format!(
            "TY  - JOUR\nTI  - A census of painted wooden wheels\nAU  - Reed, Q\n\
             PY  - 2024\nJO  - Fictional Cart Journal\nVL  - 7\n{fields}\nER  -\n"
        )
    };
    let scopus = record("DB  - Scopus\nC7  - 073021\nDO  - 10.0000/wheels");
    let peer = record("SP  - Article number 073021\nUR  - https://pubmed.ncbi.nlm.nih.gov/980001/");
    let pairs = |left: &str, right: &str| {
        review_sources(&[("one", left), ("two", right)])
            .unwrap()
            .locator_pairs()
            .complementary_ids
    };
    assert_eq!(pairs(&scopus, &peer), [[1, 2]]);
    let queue = review_sources(&[("one", &scopus), ("two", &peer)]).unwrap();
    assert!(queue.review.groups.is_empty() && queue.metadata_hints().is_empty());
    assert!(
        queue.sources[0].source.occurrences[0]
            .publication_details()
            .is_none()
    );

    for field in ["SP  - 073021", "C7  - 073021", "SP  - Article number 73021"] {
        assert!(pairs(&scopus, &peer.replace("SP  - Article number 073021", field)).is_empty());
    }
    for db in [
        "DB  - Other",
        "DB  - Scopus\nSP  - 1",
        "DB  - Scopus\nC7  - 73022",
    ] {
        assert!(pairs(&scopus.replace("DB  - Scopus", db), &peer).is_empty());
    }
    let bystander = scopus.replace("10.0000/wheels", "10.0000/bystander");
    assert!(pairs(&format!("{scopus}{bystander}"), &peer).is_empty());
    let standard = record("SP  - Article number 073021\nDO  - 10.0000/ordinary");
    assert_eq!(pairs(&format!("{standard}{bystander}"), &peer), [[1, 3]]);
}

#[test]
fn identical_and_empty_exports_keep_their_declared_source_identity() {
    let input = "TY  - JOUR\rDO  - 10.0000/example\rER  -\rstray";
    let queue = review_sources(&[("z", input), ("empty", ""), ("a", input)]).unwrap();
    let labels: Vec<_> = queue.sources.iter().map(|source| source.label).collect();
    assert_eq!(labels, ["a", "empty", "z"]);
    assert!(queue.sources[1].source.occurrences.is_empty());
    assert_eq!(queue.review.retained_records, 4);
    assert_eq!(queue.review.groups.len(), 1);
    assert_eq!(queue.review.groups[0].rows, [1, 3]);
    let entries: Vec<_> = queue
        .entries
        .iter()
        .map(|entry| (entry.label, entry.ordinal, entry.disposition))
        .collect();
    assert_eq!(
        entries,
        [
            ("a", 1, ReviewCandidate),
            ("a", 2, ReviewInput),
            ("z", 1, ReviewCandidate),
            ("z", 2, ReviewInput),
        ]
    );
}

#[test]
fn issue_ordinals_follow_file_boundaries_and_candidate_status_preserves_conflicts() {
    let a = "TY  - JOUR\nDO  - 10.0000/a\nER  -\nTY  - JOUR\nDO  - 10.0000/b\nER  -";
    let b = "TY  - JOUR\nDO  - 10.0000/b\nUR  - https://pubmed.ncbi.nlm.nih.gov/123456789012345678901/\nUR  - https://pubmed.ncbi.nlm.nih.gov/123456789012345678902/\nER  -\nTY  - JOUR\nER  -";
    let queue = review_sources(&[("first", a), ("second", b)]).unwrap();
    assert_eq!(queue.review.groups[0].rows, [2, 3]);
    assert_eq!(
        queue.review.groups[0].other_evidence,
        dedup_core::identifier_review::OtherEvidence::Conflict
    );
    assert_eq!(
        queue.review.issues,
        [(3, Issue::ConflictingPmid), (4, Issue::NoIdentifiers)]
    );
    let dispositions: Vec<_> = queue
        .entries
        .iter()
        .map(|entry| entry.disposition)
        .collect();
    assert_eq!(
        dispositions,
        [Retained, ReviewCandidate, ReviewCandidate, ReviewInput]
    );
    let source = &queue.sources[1].source;
    let first = &source.occurrences[0];
    assert_eq!(
        &source.original[first.bytes.clone()],
        &b[..b.rfind("TY  -").unwrap()]
    );
}

#[test]
fn source_labels_are_unique_bounded_and_safe_in_review_references() {
    for label in ["a", "A.b-c_2", "1", &"A".repeat(64)] {
        assert!(valid_source_label(label));
    }
    for label in [
        "",
        ".",
        "_a",
        "a:b",
        "a b",
        "a/b",
        "a\tb",
        "é",
        &"a".repeat(65),
    ] {
        assert!(!valid_source_label(label));
        assert_eq!(
            review_sources(&[(label, "")]).unwrap_err(),
            QueueError::InvalidLabel
        );
    }
    assert_eq!(review_sources(&[]).unwrap_err(), QueueError::SourceCount);
    assert_eq!(
        review_sources(&[("same", ""), ("same", "")]).unwrap_err(),
        QueueError::DuplicateLabel
    );
    let labels: Vec<_> = (0..=MAX_SOURCES).map(|i| format!("s{i}")).collect();
    let sources: Vec<_> = labels.iter().map(|s| (s.as_str(), "")).collect();
    assert_eq!(
        review_sources(&sources[..MAX_SOURCES])
            .unwrap()
            .sources
            .len(),
        MAX_SOURCES
    );
    assert_eq!(
        review_sources(&sources).unwrap_err(),
        QueueError::SourceCount
    );
}

#[test]
fn limits_apply_to_the_entire_queue_including_later_sources() {
    // Each source fits individually. Only their combined size exhausts the budget.
    let fields = "TI  - x\n".repeat(MAX_REVIEW_FIELDS / 4);
    let records = "ER  -\n".repeat(MAX_RECORDS / 4);
    let bytes = " ".repeat(MAX_REVIEW_BYTES / 4);
    for (chunk, extra, error) in [
        (fields.as_str(), "Q1  -", InputError::ReviewFieldLimit),
        (records.as_str(), "stray", InputError::RecordLimit),
        (bytes.as_str(), " ", InputError::ReviewByteLimit),
    ] {
        let mut over = ["a", "b", "c", "d"].map(|label| (label, chunk)).to_vec();
        assert!(review_sources(&over).is_ok());
        over.push(("e", extra));
        assert_eq!(review_sources(&over).unwrap_err(), QueueError::Input(error));
    }
}

#[test]
fn metadata_hints_report_large_blocks_without_expanding_pairs() {
    use dedup_core::ris::{MAX_HINT_MEMBERS, MetadataHint};
    let rec = "TY  - JOUR\nTI  - Reading the tides\nAU  - Rowan, A.\nPY  - 2020\nER  -\n";
    let input = rec.repeat(MAX_HINT_MEMBERS);
    let queue = review_sources(&[("a", &input)]).unwrap();
    assert_eq!(
        queue.metadata_hints(),
        [MetadataHint::Inspect((1..=MAX_HINT_MEMBERS).collect())]
    );
    let queue = review_sources(&[("b", rec), ("a", &input)]).unwrap();
    assert_eq!(
        queue.metadata_hints(),
        [MetadataHint::Overflow {
            first: 1,
            count: MAX_HINT_MEMBERS + 1
        }]
    );
    assert!(queue.review.groups.is_empty());
}

#[test]
fn incomplete_or_contradictory_metadata_does_not_supply_a_key() {
    use dedup_core::ris::MetadataHint;
    let base = "TY  - JOUR\nTI  - Reading the tides\nAU  - Rowan, A.\nPY  - 2020\nER  -\n";
    let mut input = base.to_owned();
    for replacement in [
        base.replace("ER  -", "T1  - Reading the tides: protocol\nER  -"),
        base.replace("ER  -", "A1  - Rowan, B.\nER  -"),
        base.replace("ER  -", "Y1  - 2021\nER  -"),
        base.replace("Reading the tides", "Reading the tides\n      in winter"),
        base.replace("PY  - 2020", "PY  - 2020/2021"),
        base.replace("PY  - 2020", "PY  - 2020/13/01"),
        base.replace("AU  - Rowan, A.", "AU  - unknown"),
        base.replace("ER  -\n", ""),
    ] {
        input.push_str(&replacement);
    }
    input.push_str(&base.replace(
        "ER  -",
        "T1  - READING THE TIDES\nA1  - rowan, a.\nY1  - 2020/03/04/\nER  -",
    ));
    let queue = review_sources(&[("test", &input)]).unwrap();
    assert_eq!(queue.metadata_hints(), [MetadataHint::Inspect(vec![1, 10])]);
}

#[test]
fn large_original_field_counts_still_accumulate_across_sources() {
    use dedup_core::ris::{SourceLimits, review_sources_with_limits};
    // A field-rich export under the byte limit crosses the ordinary per-file field limit.
    let fields = "KW  - glaze\n".repeat(23);
    let record = format!("TY  - JOUR\nTI  - Ceramic study\n{fields}ER  -\n");
    let original = record.repeat(10_000);
    let one = [("catalog", original.as_str())];
    assert_eq!(
        review_sources(&one).unwrap_err(),
        QueueError::Input(InputError::FieldLimit)
    );
    let check = |inputs| review_sources_with_limits(inputs, SourceLimits::LargeOriginals);
    assert_eq!(check(&one).unwrap().review.retained_records, 10_000);
    let all = ["catalog", "index", "register"].map(|label| (label, original.as_str()));
    assert_eq!(
        check(&all).unwrap_err(),
        QueueError::Input(InputError::ReviewFieldLimit)
    );
}

#[test]
fn author_initial_leads_need_an_uncrowded_full_citation_and_the_whole_abstract() {
    let primary = "TY  - JOUR\r\nTI  - Recording bright bands on woven surfaces\r\nAU  - Vell, Iona May\r\nAU  - Clove, Tavi\r\nPY  - 2021\r\nJO  - Loom Methods\r\nVL  - 7\r\nSP  - 18-25\r\nAB  - We compared the bands on both sides\r\n      after the final rotation.\r\nER  -\r\n";
    let alias = primary
        .replace("Vell, Iona May", "Vell, I.M.")
        .replace("Clove, Tavi", "Clove, T.")
        .replace("AB  -", "N2  -")
        .replace("\r\n      ", " ")
        .replace("\r\n", "\n");
    let leads = |a: &str, b: &str| {
        review_sources(&[("z", b), ("a", a)])
            .unwrap()
            .locator_pairs()
            .author_initials
    };
    assert_eq!(leads(primary, &alias), [[1, 2]]);
    assert_eq!(leads(&alias, primary), [[1, 2]]);
    let extra = |s: &str, fields: &str| s.replace("ER  -", &format!("{fields}\nER  -"));
    assert_eq!(
        leads(
            &extra(primary, "DO  - 10.0000/loom"),
            &extra(&alias, "UR  - https://pubmed.ncbi.nlm.nih.gov/123/")
        ),
        [[1, 2]]
    );
    for altered in [
        alias.replace("final rotation", "first rotation"),
        alias.replace("both sides", "both Sides"),
        alias.replace("I.M.", "I.A."),
        alias.replace("I.M.", "Ivan May"),
        alias.replace("I.M.", "I."),
        alias.replace("Clove, T.", "Vell, T."),
        alias.replace("AU  - Clove, T.\n", ""),
        alias.replace("18-25", "18"),
        alias.replace("woven surfaces", "woven surfaces: a protocol"),
        extra(&alias, "AB  - A second abstract"),
        extra(&alias, "DO  - invalid"),
        extra(&alias, "DO  - 10.0000/left\nDO  - 10.0000/right"),
        format!("{alias}{alias}"),
    ] {
        assert!(leads(primary, &altered).is_empty(), "{altered}");
    }
    let left = extra(primary, "DO  - 10.0000/method");
    for doi in ["10.0000/method", "10.0000/outcome"] {
        assert!(leads(&left, &extra(&alias, &format!("DO  - {doi}"))).is_empty());
    }
    let summary = "We compared the bands on both sides";
    assert!(
        leads(
            &primary.replace(summary, "Readings"),
            &alias.replace(summary, "Readings")
        )
        .is_empty()
    );
    let same = format!("{primary}{alias}");
    assert!(
        review_sources(&[("one", &same)])
            .unwrap()
            .locator_pairs()
            .author_initials
            .is_empty()
    );
}

#[test]
fn translated_titles_supply_bounded_cross_source_inspection_only() {
    let printed = "TY  - JOUR\nTI  - The colour of layered paper\nAU  - Fin, Arlo\nPY  - 2022\nJO  - Fixture Notebook\nVL  - 3\nSP  - 12\nEP  - 17\nAB  - The outer two layers reflected more light after drying.\nER  -\n";
    let local = printed.replace(
        "TI  - The colour of layered paper",
        "T1  - La couleur du papier\nTT  - THE COLOUR OF LAYERED PAPER",
    );
    let pair = |a: &str, b: &str| {
        let q = review_sources(&[("alpha", a), ("beta", b)]).unwrap();
        assert!(q.metadata_hints().is_empty());
        q.locator_pairs().translated_titles
    };
    assert_eq!(pair(printed, &local), [[1, 2]]);
    assert_eq!(pair(&local, printed), [[1, 2]]);
    for alternate in [
        local.replace("TT  -", "T3  -"),
        local.replace("TT  -", "TT  - Ambiguous\nTT  -"),
        local.replace("THE COLOUR", "THE COLOR"),
        local.replace("EP  - 17", "EP  - 18"),
        local.replace("AU  - Fin, Arlo", "AU  - Fin, A."),
        local.replace("PY  - 2022", "PY  - 2021"),
        local.replace("more light", "less light"),
        local.replace("AB  -", "N1  -"),
        local.replace("ER  -", "DO  - unsupported value\nER  -"),
    ] {
        assert!(pair(printed, &alternate).is_empty(), "{alternate}");
    }
    let add = |s: &str, field: &str| s.replace("ER  -", &format!("{field}\nER  -"));
    assert!(
        pair(
            &add(printed, "DO  - 10.0000/one"),
            &add(&local, "DO  - 10.0000/two")
        )
        .is_empty()
    );
    assert!(
        pair(
            &add(printed, "DO  - 10.0000/one"),
            &add(&local, "DO  - 10.0000/one")
        )
        .is_empty()
    );
    let crowded = printed.replace("TI  - The colour of layered paper\n", "");
    let q = review_sources(&[("alpha", printed), ("beta", &local), ("gamma", &crowded)]).unwrap();
    assert!(q.locator_pairs().translated_titles.is_empty());
    let same_file = printed.to_owned() + &local;
    let q = review_sources(&[("alpha", &same_file), ("beta", "")]).unwrap();
    assert!(q.locator_pairs().translated_titles.is_empty());
}
