//! Verify the transferred product files. Only fixed bundle member names are opened.
use super::{decisions::Decision, mapping, reviewed, sources};
use dedup_core::ris::{self, ReviewQueue, SourceLimits};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    ffi::OsString,
    fmt::Write as _,
    fs,
    io::{self, Read},
    path::Path,
};

mod consistency;

pub(super) const RECEIPT: &str = "bundle.sha256";
const VERSION: &str = "recorddedu-reviewed-bundle\t1";
const USAGE: &str = "Use verify-export --bundle FOLDER [--expect-sha256 DIGEST] [--decisions SHEET [--asreview-ris] --ris-source LABEL FILE ...]. For a folder without a receipt, use --legacy-bundle with the saved sheet and originals.";
// Each warning field appears at most once, with escaped text and a bounded source key and offsets.
const MEMBERS: [(&str, usize, bool); 6] = [
    (
        "identifier-warnings.tsv",
        ris::MAX_REVIEW_BYTES * 8 + ris::MAX_REVIEW_FIELDS * 128,
        false,
    ),
    (
        "asreview.ris",
        ris::MAX_REVIEWED_BYTES + ris::MAX_REVIEW_FIELDS,
        false,
    ),
    ("asreview.sha256", 256, false),
    ("reviewed.ris", ris::MAX_REVIEWED_BYTES, true),
    ("reconciliation.tsv", (ris::MAX_SOURCES + 2) * 256, true),
    ("mapping.tsv", mapping::MAX_MAPPING_BYTES, true),
];

pub(super) fn receipt(files: &[(&str, String)]) -> String {
    let mut entries: Vec<_> = files.iter().collect();
    entries.sort_unstable_by_key(|(name, _)| name);
    let mut text = format!("{VERSION}\n");
    for (name, data) in entries {
        writeln!(text, "{:x}  {name}", Sha256::digest(data.as_bytes())).unwrap();
    }
    text
}

fn exists(dir: &Path, name: &str) -> Result<bool, String> {
    match fs::symlink_metadata(dir.join(name)) {
        Ok(m) if m.is_file() => Ok(true),
        Ok(_) => Err(format!(
            "Expected a regular file for {name}. Copy the original bundle files into a new folder."
        )),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(format!("Cannot inspect {name}: {e}")),
    }
}

fn read(dir: &Path, name: &str, limit: usize) -> Result<String, String> {
    let file = super::open_ris(dir.join(name).as_os_str()).map_err(|e| format!("{name}: {e}"))?;
    if file.metadata().map_err(|e| format!("{name}: {e}"))?.len() > limit as u64 {
        return Err(format!("{name} exceeds the supported bundle size."));
    }
    let mut text = String::new();
    file.take(limit as u64 + 1)
        .read_to_string(&mut text)
        .map_err(|e| format!("Cannot read UTF-8 {name}: {e}"))?;
    if text.len() > limit {
        return Err(format!("{name} exceeds the supported bundle size."));
    }
    Ok(text)
}

pub(super) struct Request<'a> {
    dir: &'a Path,
    supplied: Option<String>,
    require_companion: bool,
    pinned: bool,
}

pub(super) fn valid_digest(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|b| b.is_ascii_hexdigit())
}

impl<'a> Request<'a> {
    pub(super) fn open(
        dir: &'a Path,
        legacy: bool,
        expected: Option<&str>,
    ) -> Result<Self, String> {
        let supplied = match (exists(dir, RECEIPT)?, legacy) {
            (true, false) => Some(read(dir, RECEIPT, 2048)?),
            (false, true) if expected.is_none() => None,
            (false, false) => {
                return Err(
                    "Missing bundle.sha256. Recopy the complete folder. For an older export, use \
             --legacy-bundle with --decisions and its named originals."
                        .into(),
                );
            }
            (true, true) => {
                return Err(
                    "This folder contains bundle.sha256. Use --bundle to verify it.".into(),
                );
            }
            (false, true) => {
                return Err(
                    "An export without a receipt cannot match an expected receipt digest.".into(),
                );
            }
        };
        if let Some(text) = &supplied {
            if text.lines().next() != Some(VERSION) {
                return Err("Unrecognized bundle.sha256 format. Obtain the original receipt or use a verifier supporting its version.".into());
            }
            if expected.is_some_and(|hash| {
                !hash.eq_ignore_ascii_case(&format!("{:x}", Sha256::digest(text.as_bytes())))
            }) {
                return Err("bundle.sha256 differs from the expected receipt digest. Check the transfer and the recorded value.".into());
            }
        }
        Ok(Self {
            dir,
            supplied,
            require_companion: false,
            pinned: expected.is_some(),
        })
    }

    fn check_receipt(&self, computed: &str) -> Result<(), String> {
        let Some(supplied) = &self.supplied else {
            return Ok(());
        };
        if supplied != computed {
            for (name, _, _) in MEMBERS {
                let suffix = format!("  {name}");
                let recorded = supplied.lines().find(|l| l.ends_with(&suffix));
                let actual = computed.lines().find(|l| l.ends_with(&suffix));
                if actual != recorded {
                    return Err(format!(
                        "{name} differs from the file list or SHA-256 in {RECEIPT}. Recopy the complete export into a new folder."
                    ));
                }
            }
            return Err(format!(
                "Invalid or altered {RECEIPT}. Obtain the original receipt."
            ));
        }
        Ok(())
    }

    fn report(&self, status: &str, computed: &str) {
        let receipt_digest = if self.supplied.is_some() {
            format!("{:x}", Sha256::digest(computed.as_bytes()))
        } else {
            "absent".into()
        };
        println!(
            "result\treceipt_sha256\texpected_digest_check\n{status}\t{receipt_digest}\t{}",
            if self.pinned {
                "matched"
            } else {
                "not_supplied"
            }
        );
    }

    pub(super) fn recipient(&self) -> Result<(), String> {
        let mut files = Vec::new();
        for (name, limit, required) in MEMBERS {
            if exists(self.dir, name)? {
                files.push((name, read(self.dir, name, limit)?));
            } else if required {
                return Err(format!("Missing {name}. Recopy the complete export."));
            }
        }
        let computed = receipt(&files);
        self.check_receipt(&computed)?;
        let files: BTreeMap<_, _> = files.into_iter().collect();
        consistency::check(&files)?;
        self.report("bundle_consistent_without_originals", &computed);
        Ok(())
    }

    pub(super) fn verify_sources(
        mut self,
        sheet: &std::ffi::OsStr,
        paths: &[OsString],
        limits: SourceLimits,
        require_companion: bool,
    ) -> Result<(), String> {
        self.require_companion = require_companion;
        sources::run_action(sources::Action::VerifyBundle(sheet, self), paths, limits)
    }

    pub(super) fn replay(
        &self,
        queue: &ReviewQueue<'_>,
        manifest: &[String],
        decisions: &[Decision],
    ) -> Result<(), String> {
        let computed = self.reproduced_receipt(queue, manifest, decisions)?;
        let status = if self.supplied.is_some() {
            "bundle_reproduced_from_originals_and_sheet"
        } else {
            "legacy_payload_reproduced_without_receipt"
        };
        self.report(status, &computed);
        Ok(())
    }

    /// Rebuild and compare all bundle members without printing a verification report.
    pub(super) fn reproduced_receipt(
        &self,
        queue: &ReviewQueue<'_>,
        manifest: &[String],
        decisions: &[Decision],
    ) -> Result<String, String> {
        let companion = self.require_companion
            || exists(self.dir, "asreview.ris")?
            || exists(self.dir, "asreview.sha256")?;
        let files = reviewed::prepare(queue, manifest, decisions, companion)?.into_files();
        let computed = receipt(&files);
        self.check_receipt(&computed)?;
        for (name, _, _) in MEMBERS {
            let expected = files.iter().find(|(n, _)| *n == name);
            let present = exists(self.dir, name)?;
            match (present, expected) {
                (false, None) => {}
                (true, Some((_, content))) => {
                    let file = super::open_ris(self.dir.join(name).as_os_str())
                        .map_err(|e| format!("{name}: {e}"))?;
                    if !super::same_bytes(file, content.as_bytes())
                        .map_err(|e| format!("Cannot check {name}: {e}"))?
                    {
                        return Err(format!(
                            "{name} differs from the export reproduced from these originals and saved decisions. Check the sheet or export to a new folder."
                        ));
                    }
                }
                (false, Some(_)) => {
                    return Err(format!(
                        "Missing {name}, required by these originals and decisions. Re-export the saved sheet into a new folder."
                    ));
                }
                (true, None) => {
                    return Err(format!(
                        "Unexpected {name} for these originals and decisions. Check which export was transferred."
                    ));
                }
            }
        }
        Ok(computed)
    }
}

pub(super) fn run(args: &[OsString], limits: SourceLimits) -> Result<(), String> {
    let [flag, dir, rest @ ..] = args else {
        return Err(USAGE.into());
    };
    let legacy = flag == "--legacy-bundle";
    let dir = Path::new(dir);
    let (expected, rest) = match rest {
        [option, digest, tail @ ..] if option == "--expect-sha256" => {
            let valid = digest
                .to_str()
                .filter(|v| valid_digest(v))
                .ok_or("Expected a 64-digit SHA-256 of bundle.sha256.")?;
            (Some(valid), tail)
        }
        _ => (None, rest),
    };
    let request = Request::open(dir, legacy, expected)?;
    match rest {
        [] if !legacy => request.recipient(),
        [option, sheet, paths @ ..] if option == "--decisions" => {
            let (require_companion, paths) = match paths {
                [flag, tail @ ..] if flag == "--asreview-ris" => (true, tail),
                _ => (false, paths),
            };
            request.verify_sources(sheet, paths, limits, require_companion)
        }
        _ => Err(USAGE.into()),
    }
}
