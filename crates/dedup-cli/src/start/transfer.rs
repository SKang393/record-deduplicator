//! Guide a recipient from a read-only folder check to replay with the reviewer's files.
use super::{ask, ask_path, ask_source_path};
use crate::{bundle::Request, decisions, reviewed, sources};
use dedup_core::ris::{self, SourceLimits};
use std::{
    ffi::OsString,
    fs,
    io::{BufRead, ErrorKind},
    path::{Path, PathBuf},
};

fn recovery_folder(input: &mut dyn BufRead, received: &Path) -> Result<Option<PathBuf>, String> {
    // Resolve the existing parent, including junctions, before placing any staging files.
    let received =
        fs::canonicalize(received).map_err(|e| format!("Cannot locate received folder: {e}"))?;
    while let Some(answer) = ask_path(
        input,
        "New recovery folder outside the received folder (Enter to stop):",
    )? {
        if answer.is_empty() {
            break;
        }
        let path = Path::new(&answer);
        let parent = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let (Some(name), Ok(parent)) = (path.file_name(), fs::canonicalize(parent)) else {
            eprintln!("Choose a new folder name under an existing directory.");
            continue;
        };
        if parent.starts_with(&received) {
            eprintln!("Choose a folder outside the received folder so the transfer stays intact.");
            continue;
        }
        let destination = parent.join(name);
        match reviewed::require_new_destination(&destination) {
            Ok(()) => return Ok(Some(destination)),
            Err(e) if e.kind() == ErrorKind::AlreadyExists => eprintln!("{e}"),
            Err(e) => return Err(format!("Cannot inspect recovery destination: {e}")),
        }
    }
    Ok(None)
}

pub(super) fn run(input: &mut dyn BufRead, limits: SourceLimits) -> Result<(), String> {
    let Some(folder) = ask_path(
        input,
        "Received review folder (the folder containing reviewed.ris):",
    )?
    else {
        return Ok(());
    };
    let dir = Path::new(&folder);
    if !dir.is_dir() {
        return Err(
            "Choose the received export directory, then run the transfer check again.".into(),
        );
    }
    let digest = loop {
        let Some(answer) = ask(
            input,
            "Receipt SHA-256 supplied separately by the sender (Enter for internal consistency only):",
        )?
        else {
            return Ok(());
        };
        let value = answer.trim();
        if value.is_empty() {
            break None;
        }
        if crate::bundle::valid_digest(value) {
            break Some(value.to_owned());
        }
        eprintln!("Paste all 64 hexadecimal digits of the separate receipt digest.");
    };
    let pin = digest.as_deref();
    let result = Request::open(dir, false, pin).and_then(|r| r.recipient());
    match &result {
        Ok(()) if pin.is_some() => eprintln!(
            "The folder is internally consistent and its receipt matches the digest you supplied. Source replay still needs the saved sheet and originals."
        ),
        Ok(()) => eprintln!(
            "The folder is internally consistent. Its receipt came with the files. Ask the sender for a digest through a separate trusted channel before relying on this copy, or replay from the saved sheet and originals."
        ),
        Err(error) => eprintln!("Received folder check failed. {error}"),
    }
    let legacy = result.is_err()
        && pin.is_none()
        && fs::symlink_metadata(dir.join(crate::bundle::RECEIPT))
            .is_err_and(|e| e.kind() == ErrorKind::NotFound);
    let action = loop {
        if legacy {
            eprintln!(
                "For a known older export made without a receipt, type legacy to replay its payload."
            );
        }
        if result.is_err() {
            eprintln!(
                "Ask for a fresh copy and confirm the digest with the sender. If you have the reviewer's files, type recover to build a separate export."
            );
        }
        let answer = ask(
            input,
            "Type replay to compare with the saved sheet and originals, or replay asreview to require the screening companion. Press Enter to finish:",
        )?;
        match answer.as_deref() {
            None | Some("") => {
                return result.map_err(|_| String::from("Received folder remains unverified."));
            }
            Some("replay") => break "replay",
            Some("replay asreview") => break "replay asreview",
            Some("legacy") if legacy => break "legacy",
            Some("recover") if result.is_err() => break "recover",
            _ => eprintln!("Choose one of the listed actions."),
        }
    };
    let stopped = || String::from("Stopped before source replay or recovery completed.");
    let sheet = ask_path(input, "Existing saved decision sheet path:")?.ok_or_else(stopped)?;
    let sheet = Path::new(&sheet);
    let text = decisions::read_sheet(sheet.as_os_str())?;
    let labels = decisions::saved_source_labels(&text);
    if labels.is_empty() || labels.iter().any(|label| !ris::valid_source_label(label)) {
        return Err(
            "Choose a saved named-RIS decision sheet with its original source labels.".into(),
        );
    }
    let mut paths = Vec::<OsString>::new();
    for label in labels {
        eprintln!("Select the original RIS for saved label '{label}'. A renamed copy is fine.");
        let path = ask_source_path(input)?.ok_or_else(stopped)?;
        paths.extend(["--ris-source".into(), label.into(), path.into()]);
    }
    if action != "recover" {
        let replay = Request::open(dir, action == "legacy", pin).and_then(|request| {
            request.verify_sources(
                sheet.as_os_str(),
                &paths,
                limits,
                action == "replay asreview",
            )
        });
        match replay {
            Ok(()) => {
                eprintln!(
                    "The received export files were reproduced from the saved decisions and exact named originals."
                );
                return Ok(());
            }
            Err(error) => {
                eprintln!("Source replay failed. {error}");
                if ask(input, "Type recover to rebuild from these review materials in a new folder, or press Enter to finish:")?.as_deref() != Some("recover") {
                    return Err("Received folder remains unverified against the originals.".into());
                }
            }
        }
    }
    let include_asreview = loop {
        let answer = ask(
            input,
            "Which export did the reviewer intend? Type standard for reviewed RIS, or asreview to include the screening companion:",
        )?;
        match answer.as_deref() {
            Some("standard") => break false,
            Some("asreview") => break true,
            None | Some("") => return Err(stopped()),
            _ => eprintln!("Choose standard or asreview. Check with the reviewer if unsure."),
        }
    };
    let directory = recovery_folder(input, dir)?.ok_or_else(stopped)?;
    sources::run_action(
        sources::Action::Recover {
            sheet: sheet.as_os_str(),
            directory: &directory,
            include_asreview,
            pin,
            input,
        },
        &paths,
        limits,
    )
}
