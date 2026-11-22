//! Read-only adjudication evidence for a separately saved sheet and reviewed bundle.
use super::{
    bundle,
    decisions::{self, Decision},
};
use dedup_core::ris::ReviewQueue;
use sha2::{Digest, Sha256};
use std::{
    ffi::{OsStr, OsString},
    io::{self, Write},
    path::Path,
};

pub(super) struct Request<'a> {
    sheet: &'a OsStr,
    directory: &'a Path,
    pins: Option<[&'a str; 4]>,
}

impl<'a> Request<'a> {
    pub(super) fn snapshot(sheet: &'a OsStr, directory: &'a Path) -> Self {
        Self {
            sheet,
            directory,
            pins: None,
        }
    }

    pub(super) fn parse(
        sheet: &'a OsStr,
        directory: &'a Path,
        rest: &'a [OsString],
    ) -> Result<(Self, &'a [OsString]), String> {
        let mut request = Self::snapshot(sheet, directory);
        if rest.first().is_some_and(|flag| flag == "--expect-sha256") {
            let [_, first, second, last, receipt, sources @ ..] = rest else {
                return Err("Supply four SHA-256 values for the first sheet, second sheet, final sheet and bundle receipt.".into());
            };
            let digest = |s: &'a OsString| {
                s.to_str()
                    .filter(|s| bundle::valid_digest(s))
                    .ok_or("Expected a 64-digit SHA-256 for each sheet and the receipt.")
            };
            request.pins = Some([
                digest(first)?,
                digest(second)?,
                digest(last)?,
                digest(receipt)?,
            ]);
            Ok((request, sources))
        } else {
            Ok((request, rest))
        }
    }

    pub(super) fn verify(
        &self,
        passes: [&OsStr; 2],
        pass_digests: &[String; 2],
        queue: &ReviewQueue<'_>,
        manifest: &[String],
        metadata: bool,
    ) -> Result<Verified, String> {
        let path = Path::new(self.sheet)
            .canonicalize()
            .map_err(|e| format!("Cannot locate final sheet: {e}"))?;
        for pass in passes {
            if Path::new(pass)
                .canonicalize()
                .map_err(|e| format!("Cannot locate first-pass sheet: {e}"))?
                == path
            {
                return Err("Supply the separately saved final sheet.".into());
            }
        }
        let text = decisions::read_sheet(self.sheet)?;
        let final_digest = format!("{:x}", Sha256::digest(text.as_bytes()));
        if let Some([first, second, last, _]) = self.pins {
            for (role, actual, expected) in [
                ("First", &pass_digests[0], first),
                ("Second", &pass_digests[1], second),
                ("Final", &final_digest, last),
            ] {
                if !actual.eq_ignore_ascii_case(expected) {
                    return Err(format!("{role} sheet differs from its expected SHA-256."));
                }
            }
        }
        let sheet = decisions::parse_sheet(&text, queue, manifest)
            .map_err(|e| format!("Final sheet: {e}"))?;
        if sheet.metadata_hints.is_some() != metadata {
            return Err(
                "The final sheet must use the same review mode as both first passes.".into(),
            );
        }
        let bundle = bundle::Request::open(self.directory, false, self.pins.map(|p| p[3]))?;
        let receipt = bundle.reproduced_receipt(queue, manifest, &sheet.decisions)?;
        let receipt_digest = format!("{:x}", Sha256::digest(receipt.as_bytes()));
        // The receipt read before replay must still identify the verified files.
        bundle::Request::open(self.directory, false, Some(&receipt_digest))?;
        if decisions::read_sheet(self.sheet)? != text {
            return Err("Final decision sheet changed during bundle replay.".into());
        }
        Ok(Verified {
            decisions: sheet.decisions,
            final_digest,
            receipt_digest,
            pinned: self.pins.is_some(),
        })
    }
}

pub(super) struct Verified {
    decisions: Vec<Decision>,
    final_digest: String,
    receipt_digest: String,
    pinned: bool,
}

impl Verified {
    pub(super) fn write_header(&self, out: &mut impl Write) -> io::Result<()> {
        let basis = if self.pinned {
            "matched-supplied-pins"
        } else {
            "current-snapshot-only"
        };
        writeln!(
            out,
            "audit_basis\t{basis}\nfinal_sheet_sha256\t{}\nreplayed_receipt_sha256\t{}",
            self.final_digest, self.receipt_digest
        )
    }

    pub(super) fn write_choice(
        &self,
        out: &mut impl Write,
        queue: &ReviewQueue<'_>,
        i: usize,
        first: &Decision,
        second: &Decision,
    ) -> io::Result<()> {
        let choice = &self.decisions[i];
        let matches = match choice {
            Decision::NotCandidate => "outside-scope",
            Decision::Pending => "pending",
            _ => match (choice == first, choice == second) {
                (true, true) => "both",
                (true, false) => "first",
                (false, true) => "second",
                (false, false) => "neither",
            },
        };
        write!(
            out,
            "\t{}\t{}\t{matches}",
            choice.label(queue),
            choice.mapping_rationale().map_or("", |(_, r)| r)
        )
    }
}
