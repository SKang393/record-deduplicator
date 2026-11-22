# Record Deduplicator

[![CI](https://github.com/SKang393/record-deduplicator/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/SKang393/record-deduplicator/actions/workflows/ci.yml)
[![Windows build checks](https://img.shields.io/badge/Windows-build%20checks-0078D4)](https://github.com/SKang393/record-deduplicator/actions/workflows/ci.yml)
[![macOS build checks](https://img.shields.io/badge/macOS-build%20checks-555555)](https://github.com/SKang393/record-deduplicator/actions/workflows/ci.yml)

Record Deduplicator is an offline command-line tool for reviewing duplicate
bibliographic records before literature screening. Load named UTF-8 RIS files,
inspect the original citations, save decisions in a review sheet, and export
the retained records with a mapping back to each source. A separate two-column
DOI/PMID input produces an identifier report.

A reviewer chooses each copy to remove. Distinct reports of the same study and
unresolved records can travel together into screening. The original downloads
remain intact.

## First review and search updates

1. Run `dedup start` (`.\dedup.exe start` in Windows PowerShell). Enter a new sheet
   path and give each original RIS download its own label. Type `review` to see
   pending groups. Compare two occurrences with `:inspect catalog:1,index:1`.
2. Edit the saved TSV. Mark a keeper `keep` and a confirmed identifier copy
   `duplicate-of=catalog:1`. For a metadata-only copy, use
   `verified-duplicate-of=catalog:1` followed by a tab and your reason.
   Leave uncertain rows `pending`. A `blocker` row on reopen identifies a proposed
   removal that prevents export. Inspect the named set and revise the sheet.
   Save the sheet, enter a new export folder
   in the guide, check the counts and type `write`.
3. For a later search, run `dedup start` with the earlier sheet, all its original
   downloads and the additional downloads under new labels. At confirmation,
   type `update` and enter a new folder. Review `carry-forward.tsv` for the
   earlier choices carried or deferred, and edit the new `choices.tsv`.
   A changed group or keeper needs fresh review. A shared DOI can connect
   separate reports. To start a cumulative review with every choice pending,
   enter a new sheet path at the first prompt.
4. Reopen any saved sheet with its own named downloads and type `yes`.
   Copy the whole export folder. To check a received copy, run `dedup start` and type `:transfer` at the first prompt.
   Use `dedup trace <mapping.tsv> <label:ordinal> <originals-directory>`
   for the source bytes behind a decision.

## Try the CLI without Rust

Open a successful **push** run on `main` and check its commit.
If the run has an **Artifacts** section, sign in to GitHub and select the
`recorddedu-…tar.gz` for your computer. Choose `x86_64-pc-windows-…`
for Intel/AMD Windows or `aarch64-apple-darwin` for Apple silicon.
The filename includes the commit prefix. The packaging step prints the archive's
SHA-256 digest. Artifacts expire after seven days. If the run has no download
for your platform, [build from source](#build-from-source).
[Main workflow runs](https://github.com/SKang393/record-deduplicator/actions/workflows/ci.yml?query=branch%3Amain+event%3Apush)

Extract the archive (for example, `tar -xzf <downloaded-filename>`) and open
a terminal in the extracted `recorddedu-…` directory. `BUILD.txt` identifies
the commit and compiler. `SHA256SUMS` gives the executable digest. These are
development builds without publisher signing or macOS notarization.

### Start a review with your own exports

In a build with guided setup, run **`.\dedup.exe start`** in Windows
PowerShell or **`./dedup start`** in macOS Terminal. At the prompts:

1. Enter the full path for your decision sheet in an existing project folder,
   for example a file named `Review choices.tsv`. Use the saved sheet's path
   to return to a review.
2. Give your first export a short label such as `catalog`, then paste its
   RIS file path on the next line. To copy a full path, use **Copy as path**
   in Windows Explorer or select the file in Finder and press **Option-Command-C**.
   Paste the path on one line, with spaces and accents as written. You can
   enclose a full path in single or double quotes. On macOS the guide also
   recognizes backslash-escaped spaces in an existing path. If it asks again
   about a new name, use plain spaces, or double-quote the full path to keep
   a literal backslash. For other shell escapes, copy the plain path from
   the file manager. Repeat for each export.
3. Press Enter at the next label prompt and check the sheet, labels and paths.
   For a new sheet, type **`review`** to create it and go straight to the
   pending groups with those sources. At the inspection prompt, choose two
   keys from a group and type `:inspect KEY,KEY`. Press Enter to stop with
   the sheet saved. To create the sheet and print the full queue instead,
   type `yes` at setup confirmation. For a saved sheet, type `yes` to reopen.
   Type `:cancel` at any prompt to stop.
4. For a new sheet, the guide reports how many rows start pending. The full queue's
   `candidate_records` and `groups` count shared DOI or PMID matches only.
   The sheet also includes editable metadata candidates. Open it in a plain-text editor or
   [edit it in LibreOffice Calc](#edit-the-decision-sheet-in-libreoffice-calc).
   A key such as `catalog:2` means the second RIS record in the export labeled `catalog`.
   Use `keep` to retain a report. If you choose `keep-with-reason`, the
   decision sheet and exported `mapping.tsv` store your note in plain text.
   The reviewed RIS and ordinary trace omit the note.
   You can leave the guide open while you edit the sheet. After saving,
   type `:pending` to see the current groups and keepers, or inspect a pair
   directly. The guide checks the original files and validates the edited sheet
   before showing the results.
   To reopen a closed session, run the guide again with the same labels and
   original files.
   It checks their fingerprints and shows pending decisions and keeper context.
   If you moved or renamed a download, enter its new path under its original
   label. If its SHA-256 differs, the guide names the label and shows the
   saved hash. Run the guide again with the same sheet and select the original
   download for that label. Your saved choices carry over.
   To carry decisions into a later search, include the new downloads and type `update` at confirmation. See [Add a later search export](#add-a-later-search-export).
   At the reopened prompt, type `:leads` for the inspection-only pairs from
   the original queue, even when the pending count is zero. Copy both keys
   from a row into `:inspect KEY,KEY` to read the two source records.
   The list includes previously viewed pairs. Viewing a pair saves no verdict.
   A removal requires a separately eligible decision in the sheet. To revisit
   a pair after export, keep both keys and
   [link your assessment to the exported records](#record-a-reviewers-assessment-of-two-retained-occurrences).
   If you remember the citation but neither key, type `:find marsh transects`
   or `:find Reed`. To narrow a surname search, use
   `:find --author Reed | marsh transects`. If a short title appears in several
   journals, use `:find --venue Fable Ecology | marsh transects`. The guide
   searches every selected export, including occurrences outside the suggested groups.
5. When several groups are pending, the guide repeats the first
   group just before the inspection prompt. Type `:inspect KEY,KEY` to compare
   records from any pending row. You can paste two keys from the pending
   column, even when `keep=` is empty. To compare a pending record with a
   previously reviewed member, use a second key from that row's `keep=` or
   `assigned=` list.
   The guide shows both original records and returns to the prompt.
   Press Enter to close this session, or enter a new
   folder path to preview an export. Choose a folder name inside an existing
   directory, which can be outside the project. If that folder already exists,
   enter a different path at the next prompt. The guide rereads the saved
   decisions when you request the preview. Check the sheet path,
   destination, explicit duplicate count, and how many pending records will
   be kept. If a marked copy and its keeper share a DOI or PMID and their
   titles differ only in the final words “protocol” and “results”, the guide
   lists their keys before confirmation. It also flags explicit opposing RIS
   work types (`M3` of “protocol” or “study protocol” versus “results” or
   “results article”, ignoring case). Those words can describe separate
   reports or label parts of one report. A separate notice may repeat an
   article's DOI. The preview flags a leading `Correction:`, `Correction to:`,
   or `Erratum:` followed by the other record's full title, ignoring case and
   extra spaces.
   It skips this cue when both titles have notice prefixes, the unprefixed
   record is labeled correction or erratum in `M3`, or both records have
   the same supported final pagination. If unsure, cancel, reopen the sheet
   and compare the keys with `:inspect`. Type `write` to save the three
   files, or press Enter to cancel. If a saved decision changes after the
   preview, the guide validates the edited sheet when you type `write`.
   A valid decision change brings up a fresh preview. The guide also rereads
   the sources and sheet after writing the temporary files, just before
   publishing the folder. If the sheet bytes changed during writing, a valid
   save brings up a fresh preview even when the counts match. Check the saved
   choices and type `write` again to export, or press Enter to cancel.
   A change to the source bytes stops the export. Keep the inputs stable until
   the destination appears. These checks read the files without locking them.
   [Check the RIS and mapping together](#reconcile-a-reviewed-export-before-screening)
   before opening `reviewed.ris` in your reference manager. Use
   `mapping.tsv` for individual decisions and `reconciliation.tsv` for
   counts by source. If writing stops unexpectedly, follow
   [Recover an interrupted export](#recover-an-interrupted-export).

Before choosing a keeper for screening, use the guide's `:inspect catalog:1,index:1`
with your own keys. Read the complete record under each key for fields such
as an abstract (`AB`) and keywords (`KW`). If two confirmed copies share a DOI
and only `index:1` has those fields, marking it `keep` and setting `catalog:1`
to `duplicate-of=index:1` carries them into `reviewed.ris`. Keeping the sparse
catalog copy leaves the index-only fields in the original index download.
Keep a distinct follow-up separate even if it shares that DOI.
Some exports use `N2` for the abstract. Also compare `TY` and `M3` for
publication type and `ID` or `AN` for the source's reference or accession
number. For ASReview, see the [mixed RIS handoff](#import-mixed-ris-titles-and-abstracts-into-asreview).

Leave uncertain rows pending. For a worked example of pair inspection, an
explicit decision and export, follow the [two-export walkthrough](#verify-a-copy-found-through-metadata).
To run that example, open Bash (Git Bash on Windows) in the extracted
directory and run `export PATH="$PWD:$PATH"`.

### Edit the decision sheet in LibreOffice Calc

1. Keep a backup of the last sheet that reopened successfully. Open the working
   `.tsv` as **Text CSV** in Calc. Select **Unicode (UTF-8)** and **Tab** as
   the only separator. Clear the string delimiter and turn off **Evaluate
   formulas**. Select all four preview columns (A through D) and set their
   column type to **Text**. Check that labels such as `0007` retain every zero.
2. Edit only the decision cells on occurrence rows. For a verified copy in
   a metadata-enabled sheet, enter `keep` in column B on the keeper's row.
   On the copy's row, enter, for example, `verified-duplicate-of=0007:1`
   in B and a single line explaining the evidence in C. To record why a report
   stays separate, enter `keep-with-reason` in B and the reason in C. A plain
   `keep` takes an empty C. Leave uncertain cases pending. Preserve the row
   order, occurrence keys, input rows and final `end` row.
3. Save back to the same `.tsv` using **Text CSV** with **Edit filter
   settings**. Select **Unicode (UTF-8)**, the **Tab** field delimiter and
   an empty text delimiter. Leave **Quote all text cells** off and keep the
   `.tsv` filename. Close Calc and reopen the sheet with `dedup start` and
   the original named sources to see pending decisions. Check the saved
   metadata-copy rationale in the reviewed export's `mapping.tsv` or with the
   [walkthrough's `--resume-decisions` command](#verify-a-copy-found-through-metadata).

In a synthetic trial with Calc 25.2.3.2 on Linux, Standard import converted
the source label `0007` to `7`. If the inputs or occurrence keys differ on reopen, restore
the backup and reapply the verified edits by key using Text columns. The
reader accepts trailing empty cells, LF or CRLF, and an optional UTF-8 BOM.
It checks the source fingerprints and keys. The reviewer checks the wording
of the rationale. [LibreOffice text import and export settings](https://help.libreoffice.org/latest/en-US/text/shared/guide/csv_params.html)

## Build from source

### Prerequisites

- Git.
- A current stable [Rust toolchain](https://rustup.rs/) with Cargo. The workspace
  declares Rust 1.85 or newer.
- Native build tools: the Visual Studio C++ build tools on Windows, or Xcode
  Command Line Tools on macOS (`xcode-select --install`). See the
  [Rust installation guide](https://doc.rust-lang.org/book/ch01-01-installation.html)
  for platform setup.

Build the CLI from `main` in PowerShell or a macOS terminal.

```sh
git clone --branch main https://github.com/SKang393/record-deduplicator.git
cd record-deduplicator
cargo build --release --locked -p dedup-cli
```

From the repository folder, run `.\target\release\dedup.exe start` in PowerShell
or `./target/release/dedup start` on macOS. For the shell walkthrough below,
add the executable directory to your path with `export PATH="$PWD/target/release:$PATH"`
in Bash or zsh. The CLI build requires neither Python nor Node.js.

## Usage

Use [guided setup](#start-a-review-with-your-own-exports) for your own files.
The [two-export walkthrough](#verify-a-copy-found-through-metadata) creates
synthetic inputs and shows how to verify a copy and reconcile the export.
Other examples assume `dedup` is on your path. Use `--help` for syntax or
`--version` for the build version.

### Review multiple RIS exports together

Assign a unique label to each export. This command compares two database
searches and saves the review queue to a new file.

```sh
dedup review-ids --ris-source catalog catalog.ris --ris-source index index.ris > review.tsv
```

Choose a new output filename separate from your inputs. Labels may contain 1
to 64 ASCII letters, digits, dots, hyphens or underscores and must start with
a letter or digit. They are case-sensitive. Reordering the arguments produces
the same report. Two separately labeled exports retain their own occurrences,
even when their filenames or contents are identical.

- Each `input` row records a label, byte length, occurrence count and SHA-256
  digest. Keep the files with the report. The digest lets you check that you
  are inspecting the same bytes later.
- A `candidate` row lists occurrences sharing a full DOI or PMID. For example,
  `catalog:3,index:3` points to the third occurrence in each file. Groups can
  overlap and can include several records from one file. The final column
  reports agreement, conflict or incomplete evidence for the other identifier.
- A `triage` row with signal `title_variant_locator` names two occurrences
  from different sources, at least one without a usable DOI or PMID. They share
  a year, RIS type, journal, volume and final page range or article number.
  Issue and work type must also match, including when absent. The titles
  agree across selected punctuation
  changes or after dropping one delimited subtitle of up to eight words.
  At least five title words must agree. The rule skips keys shared by more
  than four records, conflicting identifiers and differing first-author
  surnames when both names use comma form. Use `--inspect-pair` to see the
  evidence. The `inspect_only` row adds no editable decision and removes
  zero records. Either occurrence can have a sheet row through other evidence.
- A `translated_title_locator` row links two different primary titles when an
  export explicitly gives the other title in `TT`. In the guide, type `:leads`,
  then `:inspect KEY,KEY`. Both citations must occupy the same final publication
  location, year and record type, with matching ordered authors and full abstract
  wording (at least eight whitespace-separated words). A third record at that
  location, a shared identifier candidate or conflicting or unsupported DOI/PMID
  evidence withholds this lead. Database accession numbers are not match keys.
  The comparison adds no editable decision row. A separately issued translation
  can share wording with the earlier report.
- An `author_initials_locator` row points to two records from different exports
  whose first author is written differently, for example `Veil, Iona May`
  and `Veil, I. M.`. The full author lists must correspond in order. The
  complete title (at least five words), publication year, RIS type, journal,
  volume, issue, work type and final pages or article number must agree.
  The pair must be alone in its title and location block. Each record must
  supply one abstract of at least eight words with the same wording and case
  after ignoring whitespace. Unsupported or conflicting DOI or PMID fields
  and membership in a shared-identifier group withhold this lead.
  In the guide, type `:leads`, then `:inspect KEY,KEY`. Check the original
  author spellings, notes and endpoints. Separate reports can reuse an abstract.
  The lead adds no editable row. Record a decision only where the saved sheet
  already permits it. All other occurrences stay in the export.
- A `complementary_id_locator` triage row gives an inspection lead when one
  export supplies only a DOI and another supplies only a PMID. Both occurrences
  must be free of identifier issues and shared-ID groups. They must be the only
  two occurrences at the matching title and location, with the same full title
  of at least five words, the same listed authors in order, year, RIS type,
  journal, volume and final page range or article number. Issue and work type
  must agree as well. For a record marked `DB  - Scopus` with no page fields,
  the queue can compare its `C7` article number to an article number in the
  other record's `SP` field. The `C7` value must contain at least five digits,
  optionally prefixed by `e`. Leading zeros count. A bare number in `SP` alone
  supplies only a start page. This use of `C7` is limited to inspection.
  See the [Scopus RIS field mapping](https://www.elsevier.support/scopus/answer/what-ris-format-mapping-does-scopus-use-when-exporting-results-when-exchanging-citation-information).
  Use `--inspect-pair` to read each original. A protocol
  and follow-up abstract can share a heading and printed pages. Read the
  original notes (`N1`) and abstracts (`AB`) for differences in what each
  report describes. The lead adds no editable decision, and both records
  are retained by default.
- Each `source` row gives the original half-open byte range and a disposition.
  `review_candidate` means inspect its candidate groups and any `issue` rows.
  `review_input` means inspect the record's identifier issues.
  `retained` means the occurrence has no flagged issue or shared identifier.
  All three dispositions keep the record. Reports of the same study that
  share only a title, accession or study identifier stay separate.

If a single original RIS export exceeds 16 MiB or 250,000 tagged fields, start
the guide with `dedup --large-originals start`. Select the intact file under
one source label and include the other exports in the same review. The option
lets one file use the remaining combined budget of 48 MiB and 750,000 tagged
fields. The 100,000-occurrence limit still covers the whole review.

Use the same option each time you reopen the sheet, inspect a pair, export
decisions, or trace a result involving the large original. File hashes,
one-based ordinals and byte spans refer to the original download. These commands
reopen a saved sheet and trace one exported occurrence.

```sh
dedup --large-originals review-ids --resume-decisions choices.tsv --ris-source catalog catalog.ris --ris-source index index.ris
dedup --large-originals trace reviewed/mapping.tsv catalog:1 originals
```

By default the command accepts up to 128 named files, each up to 16 MiB and
250,000 tagged fields. Together they may contain up to 48 MiB, 100,000
occurrences and 750,000 tagged fields. Input errors and exceeded limits
stop the run before it writes any report rows. An empty source counts as zero
occurrences. If a named source contains a fragment, an unclosed record, or a
malformed line, the command stops before creating a decision sheet. The error
identifies the first damaged occurrence by label, ordinal and byte range.
If an interrupted field runs into the next export's UTF-8 BOM and `TY`
header, the error also gives the byte offset of that BOM. Retrieve the
complete batch and supply each original export under its own label. With
no BOM or line break at the join, a `TY` header can read as field text and
two records can map to one occurrence.
Run `dedup review-ids --ris <file>` for a read-only diagnostic report.

### Check downloaded batches against a search snapshot

Run `--check-coverage` once per database search as it stood at export time.
Copy the expected total or inclusive batch ranges from that search log.
List the files actually received with `--ris-source`. Give a later search
update its own invocation, even if it uses the same database and batch labels.
The check reads the original RIS and prints pre-deduplication occurrence
counts and file fingerprints to standard output. You assign each file to its
snapshot using the search log.

For a synthetic walkthrough, run these Bash commands with `dedup` on your path.
The two batches deliberately include one report twice.

```sh
cd "$(mktemp -d)"
record() { printf 'TY  - JOUR\nTI  - %s\nER  -\n' "$1"; }
{ record Estuary; record Inlet; } > first.ris
{ record Inlet; record Delta; } > second.ris
record Inlet > short.ris
record Soundings > update.ris

survey() { dedup review-ids --check-coverage coast-day1 --expected-total 4 "$@"; }
planned() { survey --batch-range first 1-2 --batch-range second 3-4 "$@"; }
planned --ris-source first first.ris --ris-source second second.ris
dedup review-ids --check-coverage coast-update --expected-total 1 --ris-source first update.ris
```

The first check reports four parsed occurrences and `matched_expectations`.
The update independently reports one. Both commands exit with code 0.
When counts or ranges disagree, or batch labels share a file fingerprint,
exit code 2 accompanies a coverage report on standard output. Invalid
arguments or unreadable or malformed RIS also produce exit code 2, with a
diagnostic on standard error and no coverage report. Try the following checks
individually.

```sh
planned --ris-source first first.ris
planned --ris-source first first.ris --ris-source second short.ris
survey --batch-range first 1-2 --batch-range second 2-3 --ris-source first first.ris --ris-source second second.ris
planned --ris-source first first.ris --ris-source second first.ris
```

| Change | What the check reports |
|---|---|
| Omit the whole second file | `missing_batch` for positions 3–4 and two parsed out of four |
| Supply a shorter, well-formed second file | `batch_count_mismatch` for `second`, one parsed out of two |
| Declare overlapping ranges | `range_overlap` at position 2 and `range_gap` at position 4, even though four records parsed |
| Supply the first download for both ranges | `counts_and_ranges` still matches. `source_flag` reports `repeated_source_bytes` for labels `first,second`. |

Use `--expected-total` alone when the log has only a total. With
`--batch-range` alone, the check covers the window from the first declared
position to the last. Supply both to check the entire numbered interval.
A repeated-bytes flag means two or more labels in this snapshot share a
SHA-256 fingerprint of the original file bytes. Renaming a download preserves
its fingerprint. Changing its line endings changes the fingerprint even when
every normalized RIS field is identical. Two distinct batches can share
individual records and pass. Check the flagged labels against the search log.
An equally sized batch of different records can also pass. Counts and file
fingerprints alone cannot establish record identity. PRISMA-S lists records
retrieved per source and deduplication methods as separate reporting items. [PRISMA-S, items 15 and 16](https://doi.org/10.1186/s13643-020-01542-z)

### Bring a BibTeX export into a named RIS review

Suppose one database supplied `catalog.ris` and another supplied a UTF-8
`index.bib`. Keep both originals. With [bibutils](https://sourceforge.net/p/bibutils/home/Bibutils/)
installed, these Bash commands convert the BibTeX to a separate RIS file
and show the queue. Use a new conversion directory for each export.

```sh
mkdir converted && (
  set -o pipefail
  bib2xml -i utf8 index.bib | xml2ris -o utf8 > converted/index.ris
) && dedup review-ids --ris-source catalog catalog.ris --ris-source index converted/index.ris
```

If the database identifies the BibTeX encoding as ISO-8859-1, first create
a UTF-8 copy at a new path with
`iconv -f ISO-8859-1 -t UTF-8 index.bib > index-utf8.bib`. Use
`index-utf8.bib` in the `bib2xml -i utf8` command above. If the encoding
is unknown, request a UTF-8 export. In a synthetic bibutils 7.2 conversion,
passing ISO-8859-1 directly to `bib2xml` garbled an accented author initial
even though every citation key and the entry count survived. Converting to
UTF-8 first preserved the accent, but `Reed, É.` became `Reed, É`. This
changed which copies appeared together for metadata review.

Compare the index `input` occurrence count with the original BibTeX entry
count. Check the citation keys, titles, author names and identifiers against
the converted RIS. In the tested bibutils 7.2 example, citation keys became RIS `ID`
values, a quoted comma survived in the title and a wrapped abstract became
one line. Naming a raw BibTeX file with a `.ris` suffix still produces a
fragment error in the named review. Use the converted file for this step.

Once the counts and fields reconcile, create the sheet with
`--init-decisions choices.tsv` before the same two `--ris-source` arguments.
Inspect candidate pairs, mark a keeper and enter `duplicate-of=<keeper key>`
only for a confirmed copy. Leave unresolved rows pending. Use
`--export-reviewed choices.tsv reviewed` with the same named RIS files.
Save the original BibTeX, its SHA-256, the converter version and the exact
converted RIS alongside the sheet. For `index`, the saved fingerprint and
the byte ranges in `mapping.tsv` refer to `converted/index.ris`. The RIS
`ID` links a converted record back to its BibTeX citation key in this example.

To reproduce the six-occurrence synthetic check with bibutils on your path,
run `python scripts/check_mixed_export.py target/release/dedup` (use
`dedup.exe` on Windows).

### Verify a copy found through metadata

This example creates a catalog article, an index copy missing its DOI, and
an index record with an extra subtitle at the same journal location. After
adding the extracted or source-built CLI to your path as shown above, run
the blocks in the same Bash session (Git Bash on Windows).

<!-- package-walkthrough -->
```sh
cd "$(mktemp -d)"
cat > catalog.ris <<'RIS'
TY  - JOUR
TI  - Marsh transects after spring flooding
AU  - Reed, E.
PY  - 2021
JO  - Fable Ecology
VL  - 8
SP  - 21-26
DO  - 10.0000/marsh-a
ER  -
RIS
sed '/^DO  - /d' catalog.ris > index.ris
sed '/^DO  - /d; s/^TI  - .*/&: seasonal observations/' catalog.ris >> index.ris
review() { dedup review-ids "$@" --ris-source cat catalog.ris --ris-source idx index.ris; }
review --init-metadata-decisions choices.tsv
review --inspect-pair choices.tsv cat:1 idx:1
review --inspect-pair choices.tsv cat:1 idx:2
```

Find these two lines in the queue from `--init-metadata-decisions`.

```text
triage	title_author_year_type	cat:1,idx:1	inspect_metadata_only
triage	title_variant_locator	cat:1,idx:2	inspect_only
```

The first pair has two pending sheet rows. In the comparison, both records
give the same title and author in *Fable Ecology*, volume 8, pages 21–26.
For the second pair, read the extra subtitle under `[idx:2] outside-decision-sheet`.
Each heading gives the occurrence's sheet status and original byte range.
`cat:1` is editable because of its exact-title pair with `idx:1`.
Leave `idx:2` in the export. Record the keep target and rationale for the
verified index copy by editing the two existing rows as follows.

<!-- package-walkthrough -->
```sh
awk -F '\t' '
  $1 == "cat:1" {print "cat:1\tkeep"; next}
  $1 == "idx:1" {print "idx:1\tverified-duplicate-of=cat:1\tMatched Reed, Fable Ecology 8, pages 21-26."; next}
  {print}
' choices.tsv > edit.tmp && mv edit.tmp choices.tsv
review --resume-decisions choices.tsv
review --pending-decisions choices.tsv
review --export-reviewed choices.tsv reviewed
cat reviewed/mapping.tsv
cat reviewed/reconciliation.tsv
```

In the reopened queue, the `decision` row for `idx:1` now reads
`verified-duplicate-of=cat:1` and the `rationale` row records why. The
title-variant lead still appears in that queue even though the pending view
counts zero open sheet decisions. Reconciliation counts three occurrences,
one verified copy removed and two retained. In `reviewed/mapping.tsv`,
`cat:1` and `idx:1` point to `output=1` in `reviewed/reviewed.ris`, each
with its own byte span. The `not-candidate` mapping for `idx:2` means it
falls outside this sheet and keeps its own `output=2`.

To [open this export in Zotero](#import-the-reviewed-ris-into-zotero), get
the full filename before leaving the walkthrough shell. In Git Bash on
Windows, run `cygpath -aw reviewed/reviewed.ris`. On macOS or Linux, run
`printf '%s/reviewed/reviewed.ris\n' "$PWD"`.

To undo only the copy decision, restore its row to `pending` and drop the
rationale column. Export to a fresh directory and inspect the new mapping.

<!-- package-walkthrough -->
```sh
awk -F '\t' '$1 == "idx:1" {print "idx:1\tpending"; next} {print}' choices.tsv > edit.tmp && mv edit.tmp choices.tsv
review --export-reviewed choices.tsv restored
cat restored/mapping.tsv
cat restored/reconciliation.tsv
```

The restored total shows all three retained. The kept catalog entry maps to
`output=1`, the reopened index copy to `output=2`, and the subtitled record
to `output=3`.

Every editable row starts pending. Reopening or exporting checks the original
source fingerprints. A verified copy needs an explicit keep target and a
single-line rationale of up to 512 UTF-8 bytes. All records assigned to that
target must belong to one metadata hint of at most 16 records and agree on
title, authors, year, RIS type, journal, volume and final page range or
article number (`SP`/`EP`). Work type (`M3`) and issue (`IS`) must also
agree when supplied. Conflicting supported DOIs or PMIDs block the set.
A shared DOI can belong to separate reports. When the pair lacks a corroborating
PMID, inspect both original records before marking a copy. The export blocks
a DOI removal in either direction when the title and `M3` identify a protocol
on one side and the other identifies an article without protocol wording in
its primary or translated title. A matching explicit translation, or the same
journal, year, volume, issue, numeric page range and matching substantive
abstract, can support the existing reviewer choice despite those catalogue
labels. The export also blocks disjoint numeric page ranges in the same
journal, year, numbered volume and issue when both abstracts
supply at least eight words and their wording differs within their common
length. A missing PMID, different titles, or an online-first date alone does
not block a removal. Conflicting supported identifiers still block the set.

Use `:inspect source:1,other:2` with the keys from your review to see the
original spans and evidence. Set the proposed copy to `pending` or `keep` to
retain it. Updating an older sheet returns these removal choices to pending
in the new sheet. The `carry-forward.tsv` row records the original copy,
target and reason (`pending-protocol-article` or `pending-disjoint-pages`).

Before writing a verified metadata removal, the guide flags explicit first
and second edition numbers in the RIS `ET` fields. For example, “1st field ed.”
and “Second field edition, revised” prompt a comparison. The labels must
both say “edition”, “ed” or “ed.” with the same optional one-word qualifier.
Missing or unnumbered labels such as “revised edition” still need the
reviewer's judgment. Use `:inspect` to read the original edition statements.
Leave unresolved copies and distinct reports pending or mark them keep.
Existing identifier-only sheets still open with `--resume-decisions`.

### Compare two independent first passes

In `dedup start`, enter the first saved sheet and its named original exports.
Type `compare` at confirmation and enter the second sheet. Type
`:inspect catalog:1,index:2` with two keys from the report to read the
original records alongside both choices. Press Enter to finish. To print
the same read-only comparison from the command line, run:

```sh
dedup review-ids --compare-decisions first.tsv second.tsv --ris-source catalog catalog.ris --ris-source index index.ris
```

Both sheets must use the same review mode, original source labels, exact
file bytes and editable occurrences. Within the input and decision sections,
comparison accepts reordered rows. It verifies the removal safeguards on
each entire sheet before showing either pass. The report identifies each
sheet by its SHA-256 and each occurrence by source, original ordinal and
byte span. First and second refer to the files in the order supplied.

Each row compares explicit decisions. `different-keeper` means both passes
grouped exactly the same decided occurrences and chose different copies to
keep. `keep-vs-remove` and `different-target` indicate different assignments.
`exact-agreement` includes the recorded rationale for that occurrence.
`same-choice-different-evidence` preserves differences in removal method or
written reason. Pending and outside-scope occurrences have separate statuses.
To adjudicate, create a separate sheet through the usual review, record the
chosen decisions there, then reopen and export that sheet.

### Audit a completed adjudication

Use the two first-pass sheets, the separately saved final sheet, the existing
reviewed bundle folder and the same named RIS originals. The audit reproduces
the bundle from the final decisions and compares its members with the files on
disk before printing any rows.

```sh
dedup review-ids --audit-adjudication first.tsv second.tsv final.tsv reviewed --ris-source catalog catalog.ris --ris-source index index.ris
```

This prints a **current snapshot only**. To check exact files against an earlier
record, add `--expect-sha256 FIRST SECOND FINAL RECEIPT` just before the first
`--ris-source`. Supply four independently recorded 64-digit SHA-256 values in
that order. The last value is the digest of `bundle.sha256`. Each validated
sheet binds its review mode and the labels and hashes of its original sources.
A successful pin check identifies the bytes supplied. Authorship and the time
a decision was made are outside the audit.

Each row retains the first-pass comparison, source ordinal and original byte
span. The final columns give the recorded action (including any keeper), the
verbatim final reason if present, and the pass whose complete entry matches
(`first`, `second`, `both` or `neither`). A different written reason counts as a
different entry. Unresolved and ineligible rows read `pending` and `outside-scope`.
For a guided snapshot, open the first sheet and originals in `dedup start`,
type `audit` at confirmation, then select the second sheet, final sheet and
bundle. Press Enter at any of those three prompts to cancel.

### Return to pending decisions

Reopen your saved sheet with the same named exports. This command uses the
sheet saved by the undo example above.

<!-- package-walkthrough -->
```sh
dedup review-ids --pending-decisions choices.tsv --ris-source cat catalog.ris --ris-source idx index.ris
```

The command checks the saved fingerprints and writes a read-only TSV report
to standard output. In this example the summary counts one pending occurrence
and the group row identifies its keeper.

```text
pending	title_author_year_type	idx:1	inspect_metadata_only;keep=cat:1;assigned=
```

The third column lists pending occurrences in one direct evidence group.
`keep` lists its explicitly kept members and `assigned` lists members already
marked as copies. Groups flagged for conflicting alternate IDs or containing
a record with contradictory IDs appear first. Within each tier
the order is DOI, PMID, then opt-in metadata hints. Every group with a pending
member appears, even when it has zero or several keepers. Groups can overlap and
the summary counts each pending occurrence once.

In the guide, type `:pending metadata` to show just the unresolved
title/author/year/type groups. The summary gives the pending occurrence count
for the entire sheet and the number of metadata groups shown. Use `:inspect`
to compare originals in a group. Use `:pending` for the full list or `:leads`
for inspection-only pairs.

In the reopened guide, type `:inspect idx:1,cat:1` to compare the two records
in the example above. When a group has three or more members, choose the two
you want to read. Either key can come first. Inspection leaves the sheet as saved.

Use `:find TEXT` to locate a fragment within one title (`TI` or `T1`) or
one author (`AU` or `A1`). Capitalization, repeated spaces and wrapped
lines are ignored. For a complete name, `:find Nessa de Orrel` also finds
`de Orrel, Nessa`, and either spelling can be used as the query. This
alternate spelling uses a single comma in the query or source and keeps
all name parts. Initials are searched as entered.

If you know the journal, use `:find --venue Fable Ecology | marsh transects`
to require a venue fragment and a title fragment on the same occurrence.
Each result shows the first matching `JO`, `JF` or `T2` field as supplied.
Use `:find marsh transects` to include occurrences that omit the venue or
use a different spelling or abbreviation.

Use `:find --author de Orrel | paper lattices` to require both an author
and a title fragment on the same occurrence. Each fragment must appear
within one field. Results include every matching occurrence, its key,
sheet status and title. An author hit also shows the matching `AU` or
`A1` value in source order. Several people can share a surname or initials.

If either filter returns only the occurrence you started from, search again
with one distinctive word from the title, for example `:find transects`.
This also helps when title punctuation differs between exports.
Compare the two originals with `:inspect` before making a decision.
Edit the saved sheet only when the occurrence already has a decision row.
An `outside-decision-sheet` record stays in the export. Even when you
recognize two copies, a lookup cannot authorize their removal. Leave an
uncertain editable row `pending`.

From the command line, pass the same two keys to `--inspect-pair`. Both forms
check the sheet's fingerprints and show selected citation fields in the key
order you entered. For example, a results paper and its protocol can show the
same DOI and different titles and pages. `same` and `different` compare the
full normalized field values, even when a long value is shortened onscreen.
`Reported years` compares the years in `PY`, `Y1` and `DA` when each
record supplies one unambiguous year. If a record supplies several years
in supported date forms, inspection lists them all. `RIS date fields`
shows the supplied values with their tags in source order. The meaning of
`DA` depends on the exporter and record type. Use explicit source notes
to identify an online posting or a print issue. `Y2` can carry an access
date and is visible in the original record below the summary. Metadata
matching still uses `PY` and `Y1`.
`absent` means the source has no recognized field for that value. Fields absent
on both sides are omitted. `see original` marks supplied fields that could not
be summarized, and `conflicting values` marks contradictory IDs within one
record. If a source supplies one supported identifier value alongside an
unsupported field of the same kind, the comparison shows the supported value
and labels the extra field. When the two selected occurrences contain
conflicting supported IDs, the summary names the identifier that blocks
combining them in a reviewed export.

When each occurrence has one nonempty abstract (`AB` or `N2`), inspection
compares its words in order, including continuation lines. It ignores spacing
and line wrapping and preserves case and punctuation. The summary shows the
first differing word from each side (up to 40 characters), or where one
abstract ends. A missing, empty or repeated field is labeled separately.
Different reports can reuse wording, and two copies can have editorial
differences. Use the full records below the summary to decide what each
occurrence reports.

During pair inspection, `RIS C2` shows the text supplied by each source.
Scopus uses this tag for both PMID and PMCID. A bare number alongside
`DB  - Scopus` leaves its identifier type uncertain. In RIS review, only
a supported PubMed article URL supplies a PMID for matching.
[Scopus RIS field mapping](https://www.elsevier.support/scopus/answer/what-ris-format-mapping-does-scopus-use-when-exporting-results-when-exchanging-citation-information)

Both complete records follow, with their tagged fields and continuation lines
in source order and control characters escaped for terminal display. If a record lacks a
usable final page range or article number, the comparison identifies its source
and ordinal and tells you whether it supplied any pagination fields (SP/EP).
If the records give insufficient evidence, leave the decision pending. Edit
`choices.tsv` when you reach a decision, then type `:pending` in the open
guide or rerun `--pending-decisions` from the command line. The export
preview checks the proposed removals together for conflicting identifiers.
Use `--resume-decisions` for the full queue, including input issues.

### Trace an exported occurrence to its originals

Take the occurrence key from the third column of a `map` row in
`mapping.tsv`. Give `dedup trace` that mapping, the key and the folders
containing the original downloads. In the metadata walkthrough above, the
downloads are in the current directory.

```sh
dedup trace reviewed/mapping.tsv idx:1 .
dedup trace reviewed/mapping.tsv idx:2 .
```

The first lookup shows the removed `idx:1` and its explicit keeper `cat:1`,
both at output record 1. The second shows the retained `idx:2` at output
record 2. Each row gives the matching file path, its whole-file SHA-256,
and the original half-open byte range (start included, end excluded).
The decision and output number come from that export's mapping, so you can
trace it even after editing the sheet or renaming a download. Trace checks
that the retained occurrence is at the stated position among the mapping's
retained rows. For a removed copy it checks the position of its named keeper.
Use the original mapping in its exported row order. Authenticating the
mapping itself requires independent evidence of its origin and integrity.

The command checks regular files directly inside each folder you supply.
It verifies the source fingerprint, record ordinal and byte range before
printing any rows. Byte-identical files can have multiple matching paths,
which it lists. Supply additional folders as separate arguments and quote
paths with spaces. The read-only lookup prints paths and provenance. Use
`--inspect-pair` when you also want to read the original RIS fields.

#### Record a reviewer's assessment of two retained occurrences

If you recognize an off-sheet copy during `:inspect`, keep the two keys
and your reason in your local review notes. Record how you found the pair
(manual search or a queue suggestion). After export, use the mapping you
trust from that run to link the note to both originals. This Bash example
uses the walkthrough's two retained keys. Substitute the keys you inspected
and the folder containing your original downloads.

<!-- package-walkthrough -->
```sh
mapping=reviewed/mapping.tsv
left=cat:1
right=idx:2
pair_evidence=$(dedup verify-export "$mapping" reviewed/reviewed.ris &&
  dedup trace "$mapping" "$left" . &&
  dedup trace "$mapping" "$right" .) &&
  printf '%s\n' "$pair_evidence"
```

The example prints the evidence only after all three checks succeed. In
your note, keep the RIS and mapping hashes and each occurrence's key,
source hash, byte range, mapping decision and output number. Record your
assessment separately, for example, “Same report. The publisher's note
identifies the paginated version of the online article.” Use “distinct
reports” or “unresolved” when appropriate. If both occurrences have their
own retained output number, both count toward the screening handoff. The
note records your judgment without adding a sheet row or counting a removal.

### Trace a saved keep reason

To document why you retained a distinct report, enter `keep-with-reason`
and a single-line reason (1–512 UTF-8 bytes) on its editable decision row.
For example, this editable row keeps a protocol under the key `reg:1`.

```text
reg:1	keep-with-reason	Protocol describes planned methods. The results report gives outcomes.
```

The note is saved in plain text in the decision sheet and copied to a `rationale` row in
the local export's `mapping.tsv`. Sharing either file shares the note.
The reviewed RIS contains only the retained source records. If that review's
original downloads are in `originals`, retrieve the reason with this command.

```sh
dedup trace --show-keep-reason reviewed/mapping.tsv reg:1 originals
```

This adds a `keep_reason` column to the verified trace. A plain `keep`
has an empty reason. To withdraw the note from future exports, restore
`keep`, clear the reason cell, and export to a new directory.

### Verify a transferred review folder

Send the whole export folder with its member names intact. Record the SHA-256
of `bundle.sha256` before sending and communicate it through a separate trusted
channel. On Windows, open PowerShell in the extracted program folder.

1. Run `.\dedup.exe start`. At the sheet prompt, type `:transfer`, paste the
   received folder path, then paste the separately supplied digest. Press Enter
   at the digest prompt if you only want to check the files against each other.
2. Read the result. A receipt match ties the copy to the digest you supplied.
   To check the actual decisions and source bytes, type `replay`. Select the
   existing sheet and the original RIS file for each saved label as prompted.
   Use `replay asreview` if the transfer should include the screening companion.
   Press Enter after a folder check to finish with the files untouched.
3. If a check fails, ask the sender for a complete copy and confirm the digest.
   A reviewer with the saved materials can type `recover`, choose `standard`
   or `asreview` to match the intended export, and name a new folder outside
   the received one. Check the counts and type `write`. If you supplied a
   digest, recovery checks the new receipt against it before publishing.

For the same read-only folder check from a command line:

```sh
dedup verify-export --bundle reviewed
```

A successful recipient check reports `bundle_consistent_without_originals` and
the SHA-256 of `bundle.sha256`. The receipt lists the reviewed RIS, mapping,
counts and any warning or screening companion files. The verifier also checks
copy-to-keeper links, retained output order, warning fields against the retained
RIS, and the screening companion when present. Other files in the folder are
outside the receipt. Exit 2 reports a mismatch.

For an independent transfer check, record the receipt digest before sending
the folder and give it to the recipient through a trusted channel. The recipient
can append `--expect-sha256` followed by that digest. A receipt supplied with
the files can be replaced along with them. Agreement alone cannot authenticate
the sender, their decisions or the original byte offsets.

To check the source evidence, use your saved decision sheet and all named
originals. Keep the same labels even if files or folders have been renamed.

```sh
dedup verify-export --bundle reviewed --decisions choices.tsv --ris-source cat downloads/catalog.ris --ris-source idx downloads/index.ris
```

This read-only check reproduces the export and compares every product file,
including exact warning text and field offsets in the original files. Success
reports `bundle_reproduced_from_originals_and_sheet`. Include `--asreview-ris`
after the sheet to require the screening companion explicitly. Put
`--large-originals` before `verify-export` if your review required it.

**Older folders.** If the receipt is missing, first request the complete transfer.
For a known older folder, use `--legacy-bundle` in place of `--bundle` with
the saved sheet and originals. It reports `legacy_payload_reproduced_without_receipt`
only when every expected payload matches. A record without competing identifier
fields needs no warning file. If the older exporter omitted warnings now required,
reopen the saved sheet and export to a new folder. With only the older files,
the positional check below can verify the RIS fingerprint and counts. The
original warning evidence and the intended optional files remain unconfirmed.

### Reconcile a reviewed export before screening

Before handing off a reviewed RIS file, compare its exact bytes with the output
fingerprint in the mapping from the intended run. Supply both paths, even if
you have renamed the files or moved them to different folders.

```sh
dedup verify-export reviewed/mapping.tsv reviewed/reviewed.ris
```

Exit 0 prints `matched_output_fingerprint`, both supplied paths and their
SHA-256 digests, and the RIS byte length. The mapping digest identifies the
mapping you supplied. This read-only check works with version 1 and 2 mappings
that contain an output fingerprint. A mismatch or an unreadable, missing or
ambiguous fingerprint gives exit 2 with a diagnostic and empty standard output.

If you will use the counts for reporting, supply the counts file as a third
path in the same command.

```sh
dedup verify-export reviewed/mapping.tsv reviewed/reviewed.ris reviewed/reconciliation.tsv
```

For each named source, this checks input occurrences, identifier and metadata
removals, retained occurrences, explicit keeps, combined pending and combined
outside-sheet counts against the mapping. It also checks that every total
column adds up. On success the result includes `mapped_disposition_counts_match`
and the path and SHA-256 of the supplied counts file. A mismatch exits 2
before printing a success row.

The mapping records a single `pending` status and a single `not-candidate`
status. It cannot independently verify the identifier/metadata split within
pending or the flagged/unflagged split outside the sheet. Runs with the
same per-source counts can yield indistinguishable reports. The displayed
hash identifies the file you checked. For exact reproduction, use the bundle check with the saved sheet and original downloads.

Use a mapping whose origin and integrity you trust independently. The check
compares the selected RIS bytes with that mapping's output fingerprint. If two
runs produced byte-identical RIS files, either file will pass and the result
cannot distinguish their runs or verify the review decisions.

Open `reconciliation.tsv` in the export directory. It has one row per named
source and one total row. Every count represents input occurrences. Each
removed copy counts against the source it came from, including when another
source supplied the kept record. Use `mapping.tsv` for individual decisions,
source byte spans and output ordinals.

Compare each source's `input` count with the count recorded when you exported
that batch. A download that stops after a complete `ER` record can still be
valid RIS. A repeated page can also offset a missing page in the total. Keep
the original batch boundaries and check their ranges against the search log.
For example, if a search returned 12 records and overlapping download pages
produced 14 input occurrences, the removal columns start from 14. If both
repeated occurrences were removed, subtracting all those removals from 12
would count the overlap twice. Resolve the discrepancy against the batch log
before transferring the counts to a flow diagram.

- `input = removed_id + removed_metadata + retained`. The removal columns
  count explicit duplicate decisions applied before literature screening.
- `retained = keep + pending_id + pending_metadata + outside_sheet_flagged + outside_sheet_unflagged`.
  Start with a source's pending columns to see where decisions remain open.
  A pending row with an identifier candidate counts under `pending_id` even
  if it also has a metadata hint. `pending_metadata` counts metadata-only
  rows in the opt-in sheet.
- The outside-sheet columns count exported occurrences with no decision row
  in the selected sheet. For `outside_sheet_flagged`, inspect the queue's
  `review_input` records and their input issues.

Three removed occurrences assigned to one keeper contribute three removals
for one report. The total `retained` count is the number of records sent
forward in `reviewed.ris`. It can include unresolved copies of a report
and separate reports from the same study. Use the screening log for records
actually screened, reports assessed, exclusions and studies included.

#### Recover an interrupted export

Look for the destination you chose in the guide. The exporter writes and
syncs each file in a temporary folder before renaming the folder to that
destination. A forced stop can leave a sibling named `.dedup-export-…`.
Use only the named destination for handoff.

To retry after a write error, resolve the reported problem, reopen the
same saved sheet with the same named downloads, and confirm `write` at
an unused destination such as `retry`. Check the new RIS and source counts
against its mapping.

```sh
dedup verify-export --bundle retry
```

If an earlier transfer is uncertain, take the receipt digest printed for the
successful retry. Run `dedup verify-export --bundle reviewed --expect-sha256 DIGEST`
with that value to compare the complete recorded payload. For an older folder
without a receipt, use the source-backed legacy check above.

If any file is missing or differs, hand off the verified retry folder as a unit
and preserve the earlier folder for review.

### Import mixed RIS titles and abstracts into ASReview

In a fictional two-record import, ASReview 3.0.8 with rispy 0.9.0 read
both records but stored an empty title and abstract for one. That record
used `T1` and `N2` while the other used `TI` and `AB`. To prepare a separate
RIS for this importer, use your saved decisions and the same named sources.

```sh
dedup review-ids --export-reviewed choices.tsv for-screening --asreview-ris \
  --ris-source cat catalog.ris --ris-source idx index.ris
dedup verify-export for-screening/mapping.tsv for-screening/reviewed.ris
(cd for-screening && sha256sum -c asreview.sha256)
```

On macOS, use `shasum -a 256 -c asreview.sha256` for the checksum step.
Import `for-screening/asreview.ris`. It contains the same retained
occurrences in the same order as `reviewed.ris`. Within each occurrence,
the companion spells `T1` as `TI` and `N2` as `AB` and supplies a space
after the field hyphen where the reader requires one. It takes every field
value from that occurrence alone. Multiple title fields or multiple abstract
fields in a retained occurrence stop this optional export before publication.
An ordinary export preserves those alternatives.

In the reopened ASReview project, the keeper and the pending follow-up had
separate record IDs and both stored their full title and abstract. Use
the saved RIS for source-specific `ID`, `AN`, `TY` and `M3` values. ASReview
assigns its own record IDs. The mapping fingerprints `reviewed.ris` and the
separate checksum file identifies both RIS files.

#### Trace ASReview screening decisions to the original downloads

In ASReview LAB 3.0.8, open **Collection → Export**, choose CSV, and select
both **Relevant** and **Not relevant**. The initial Relevant-only selection
returned just one of the two labeled records in this example. Include
**Not seen (yet)** if you also need unscreened records. In the CSV,
`asreview_label` is `1` for relevant, `0` for not relevant and blank for
unseen. [ASReview dataset export guide](https://asreview.readthedocs.io/en/stable/lab/progress.html#export-dataset)

The fictional keeper and follow-up shared a DOI. ASReview exported the
keeper first even though it was second in the input. Each decision could
be identified by a source field that survived the export.

| ASReview CSV field and exact value | Screening label | Retained occurrence | Saved dedup decision |
| --- | --- | --- | --- |
| `id` = `CLOCK-ID-000614` | Relevant | `idx:1` | keep |
| `accession_number` = `CLOCK-CAT-000097` | Not relevant | `cat:2` | pending |

Use the verified handoff above. Find the exact `ID` or `AN` in the original
downloads and compare the title and publication type. The named source and
the record's one-based ordinal in that download give the key for `trace`.
Check its saved disposition and the original file fingerprint and byte span.
With the two downloads in the current directory, run

```sh
dedup trace for-screening/mapping.tsv idx:1 .
dedup trace for-screening/mapping.tsv cat:2 .
```

Only link a screening decision when the evidence identifies one retained
occurrence. Source identifiers can be missing or reused. Leave ambiguous
links unresolved. ASReview's row position, group ID and a shared DOI cannot
establish that link. The follow-up's pending status belongs to deduplication
and can coexist with its later screening decision.

### Check identifiers after import

When a retained record has multiple DOI fields (including recognized DOI resolver
URLs), or multiple URLs including a recognized DOI or PubMed URL, the export
includes `identifier-warnings.tsv`. Check this file before relying on imported
identifiers. Both RIS files keep the original identifier fields in source order.

Each warning row gives the retained output number, the original source label
and one-based ordinal, and the zero-based, end-exclusive byte range of one `DO`
or `UR` field. The last column shows that field, including continuations.
Backslash, tab and line endings appear as `\\`, `\t`, `\r` and `\n`.
Other control characters use `\u{...}`. Match the occurrence to the decision
and source SHA-256 in `mapping.tsv`. Use `dedup trace` with that mapping and
the original downloads to verify the source before interpreting the fields.

For example, a fictional journal record contained three different `DO` values.
Pandoc's CSL JSON kept the first. The Zotero RIS translator kept the last.
A DOI in `DO` and a different DOI in `UR` can both survive in separate metadata
fields even when a formatted reference prints only one. Check the original for
each flagged occurrence. Repeated equivalent spellings can also trigger a warning.
A shared identifier across separate reports and a record with no identifier
each retain their existing review disposition.

### Convert reviewed RIS to CSL JSON with Pandoc

Pandoc 3.8.3 reads journal records with an abstract stored only in `N2` but omits that
abstract from CSL JSON. If your downloads use `N2`, export with
`--asreview-ris` and verify the companion checksum as described above.
Convert the companion, which uses `AB` for the abstract:

```sh
pandoc --from=ris --to=csljson --output=screening.json for-screening/asreview.ris
```

Keep the reviewed RIS, mapping and reconciliation alongside the conversion.
The mapping links review decisions to the original downloads.

### Import the reviewed RIS into Zotero

In Zotero, choose **File → Import… → A file** and select `reviewed.ris` from
the export directory. Import into a new collection so you can compare its item
count with `retained` in the total row of `reconciliation.tsv`. Pending records
count toward that total. Keep the original exports, decision sheet and
`mapping.tsv` together to trace each item back to its source occurrences.

**Find a retained pending item.** Open `mapping.tsv` read-only and filter
`type` to `map` and `signal` to `pending`. The `rows` column gives the
source label and occurrence number for [tracing the original](#trace-an-exported-occurrence-to-its-originals).
From the export folder, use Bash to verify the handoff and print the pending
keys and details.

```sh
dedup verify-export mapping.tsv reviewed.ris &&
  awk -F '\t' '$1 == "map" && $2 == "pending" {print $3 "\t" $4}' mapping.tsv
```

To read the selected record in the verified RIS, replace `3` with the
`output=` number from that row.

```sh
awk -v output=3 '/^TY  -/ {++record} record == output' reviewed.ris
```

Zotero can sort the collection in a different order. In the tested import,
RIS `AN` (accession number) appeared in the item's **Archive Location**.
Compare that exact value across the same-title items and check the other
available fields, such as pages. If the saved fields cannot distinguish one
imported item, leave the correspondence unresolved. A pending decision
concerns duplication only.

The [synthetic Zotero handoff](testdata/fixtures/README.md#zotero-ris-handoff)
includes a ready-to-import file and the fields observed in Zotero Desktop.
Zotero's [file import guide](https://www.zotero.org/support/kb/importing_standardized_formats)
lists the supported import formats.

### Add a later search export

A saved sheet resumes with exactly its original named inputs. For a cumulative
review, keep the first sheet, downloads and export together. Start a new sheet
with those same original downloads and give the later download its own label.
If reopening reports a missing source label, select its original download.
If the later label is absent from the saved sheet, use a new cumulative sheet.
Using the earlier `reviewed.ris` as input would lose the removed occurrences
and their original source keys from the new review.

For example, keep the original `catalog.ris` and `index.ris`, then add
`april.ris` under a new label. In Bash:

```sh
april() { dedup review-ids "$@" --ris-source cat catalog.ris --ris-source idx index.ris --ris-source apr april.ris; }
april --update-decisions choices.tsv april-review
april --pending-decisions april-review/choices.tsv
april --inspect-pair april-review/choices.tsv apr:1 cat:1
```

The update creates a new folder. Its `choices.tsv` uses the earlier sheet's
decision mode. Its `carry-forward.tsv` records the SHA-256 of the earlier
sheet and of the new sheet before editing, and lists what happened to each
earlier explicit choice. Keep this receipt with both sheets.

A choice and its rationale carry over when the named originals match their
saved fingerprints and the occurrence has the same editable DOI, PMID and
metadata groups. For a removal, the keeper's groups must also agree.
Changed groups require another decision. An occurrence that loses its last
editable group stays in the export. Newly eligible rows and earlier pending
rows start pending. A missing or changed earlier download, invalid decision
set, or existing destination stops the update.

Inspect the pending groups, then save any new decisions in
`april-review/choices.tsv`. To consult prior choices for still-pending rows,
run `april --pending-decisions april-review/choices.tsv --earlier-sheet choices.tsv`.
To start every row pending, use the ordinary sheet creation command with all
the named inputs.

```sh
april --export-reviewed april-review/choices.tsv reviewed-april
dedup verify-export reviewed-april/mapping.tsv reviewed-april/reviewed.ris reviewed-april/reconciliation.tsv
dedup trace reviewed-april/mapping.tsv idx:1 .
```

The new reconciliation counts occurrences across both rounds and includes
pending rows among the retained records. When verification reports
`mapped_disposition_counts_match`, use this cumulative total once.
Keep download coverage counts separate for each search snapshot.

### Review a single RIS export

```sh
cargo run --release --locked -p dedup-cli -- review-ids --ris records.ris
```

This command reads records beginning with `TY  -` and ending with `ER  -`.
LF, CRLF, and bare CR line endings may occur within the same file.
It uses the DOI field (`DO`) and DOI-resolver or PubMed article URLs in `UR`.
Numeric accession or local record IDs (`AN`, `ID`) are not inferred to be PMIDs.
A repeated equivalent identifier counts once. Unsupported or contradictory
values within a record withhold that identifier from matching. A usable ID of
the other kind can still lead to a review group, but never an automatic merge.

The report gives each record or nonblank stray fragment an occurrence number.
Each `source` line points to the original bytes: the start is inclusive and
the end is exclusive. It also reports record status, field count, and the number
of fields not used for identifier matching. Ordered and repeated fields,
indented continuations, unrecognized tags, and original line endings remain
in the source. No record is reserialized. Keep the original export; the report
is not a backup or persistent project bundle.

A missing end tag, unexpected untagged line, or fragment is reported and kept
out of matching. The retained count includes those occurrences. Files are read
without modification and rechecked against the captured bytes before review.
Use `--ris -` for standard input. The default limits are 16 MiB, 100,000
occurrences and 250,000 fields. Non-UTF-8 input or a limit violation produces
no partial report.

### Review a two-column TSV projection

```sh
cargo run --release --locked -p dedup-cli -- review-ids records.tsv
```

Use a literal tab between the header fields `doi` and `pmid`, in that order.
Each following line represents one record. Leave an unknown field empty but
keep its tab. The first data line is row 1. For example, with three rows:

```text
doi	pmid
10.0000/example	11
https://doi.org/10.0000/EXAMPLE	22
10.0000/other	22
```

Rows 1 and 2 share a DOI but disagree on PMID. Rows 2 and 3 share a PMID but
disagree on DOI. The output lists **two separate review groups**, not a cluster
of three. All three rows are retained; none is suppressed.

- The command reads a file without changing it, or reads standard input when
  the filename is `-`. Output goes to standard output. The report references
  row numbers, not identifier values. Keep the source file to inspect the rows.
- DOI comparison ignores ASCII case and known resolver prefixes. Resolver paths
  are percent-decoded once. Literal suffixes, versions and punctuation stay
  significant. Only supported ASCII DOI forms and positive digit-only PMIDs
  without leading zeros are indexed. No registry lookup is performed.
- Empty, malformed or unsupported data rows are counted and diagnosed if they
  have no usable identifier or contain a formatting error. A valid identifier
  can still contribute evidence when the other field is unsupported. There is
  no title matching and no inference about records without a shared key.
- Each group indicates whether the other identifier agrees for every member,
  conflicts, or is incomplete. Groups may overlap. The summary counts each
  candidate record once. Even full agreement never automatically merges rows.
- The TSV is an unquoted two-column projection, not a general spreadsheet or
  bibliographic file importer. LF and CRLF and an optional UTF-8 BOM are accepted.
  A wrong header, non-UTF-8 input, more than 100,000 rows, or more than 16 MiB
  of input stops the run with an error and no report.

## Development

The Rust engine is in `crates/dedup-core` and the CLI is in `crates/dedup-cli`.

Run the same source checks used in CI:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

To measure a 15,210-occurrence synthetic search, build the release CLI and
run `python scripts/check_large_review.py target/release/dedup` (use
`dedup.exe` on Windows). It checks the export against generated report
identities and prints candidate load, unresolved categories and CLI timings.

To measure title variants on 47 independently labeled synthetic occurrences,
run `python scripts/check_title_variants.py target/release/dedup`. Supply
`--before <original-cli>` to compare queues, sheet membership and export
bytes against the previous CLI. Add `--scale-targets` to count the 111
variant-title copies from the earlier scale audit separately.

Run `python scripts/check_split_identifiers.py <baseline-cli> <current-cli>`
with the baseline CLI built at `059128ad57a5` to compare direct review pairs
on the frozen search, its index and update exports alone, the title-variant
cases and a fresh synthetic contrast. The contrast includes separate abstracts
with identical citation details and checks the unchanged sheet and export.
For the 164 pairs lacking final pagination, run the same script with
`--missing-pages`, a baseline CLI built at `417b9b491ea2`, and the current CLI.
It tests exact abstract text and publisher article URLs offline on the frozen
slice and a separate ahead-of-print and follow-up fixture.

Documentation contributors can check local Markdown links with Python 3.10 or
newer:

```sh
python scripts/check_docs.py
```

## Validation

The synthetic checks exercise known inputs and decisions. Estimating accuracy on
literature searches requires independently reviewed reference labels.

## Documentation

- [Documentation index](docs/00-index.md)
- [Methodology and literature](docs/01-methodology-and-literature.md)
- [How record comparisons work](docs/02-deduplication-rules-and-pipeline.md)
- [RIS fields and source formats](docs/03-database-schemas-and-formats.md)

## Contributing

[Open an issue](https://github.com/SKang393/record-deduplicator/issues) to discuss
a bug, format requirement, or proposed change. Include your operating system,
the command you ran, and the expected and observed behavior. A small fictional example makes a bug easier to reproduce.

Keep changes focused, follow the [engine contract](docs/10-engine-contract.md),
and run the relevant checks above.

## License

Licensed under the [Apache License 2.0](LICENSE).
