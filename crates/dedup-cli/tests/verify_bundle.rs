use sha2::{Digest, Sha256};
use std::{
    fs,
    path::Path,
    process::{Command, Output},
};

fn run(root: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_dedup"))
        .current_dir(root)
        .args(args)
        .output()
        .unwrap()
}
fn ok(root: &Path, args: &[&str]) -> String {
    let result = run(root, args);
    assert!(
        result.status.success(),
        "{:?}",
        String::from_utf8_lossy(&result.stderr)
    );
    String::from_utf8(result.stdout).unwrap()
}
fn fails(root: &Path, args: &[&str], message: &str) {
    let result = run(root, args);
    assert_eq!(result.status.code(), Some(2));
    assert!(result.stdout.is_empty());
    assert!(
        String::from_utf8_lossy(&result.stderr).contains(message),
        "{:?}",
        result.stderr
    );
}
// Construct a receipt independently, including only the authored test files.
fn seal(dir: &Path) -> String {
    let mut contents = String::from("recorddedu-reviewed-bundle\t1\n");
    for name in [
        "asreview.ris",
        "asreview.sha256",
        "identifier-warnings.tsv",
        "mapping.tsv",
        "reconciliation.tsv",
        "reviewed.ris",
    ] {
        let path = dir.join(name);
        if path.exists() {
            contents.push_str(&format!(
                "{:x}  {name}\n",
                Sha256::digest(fs::read(path).unwrap())
            ));
        }
    }
    fs::write(dir.join("bundle.sha256"), &contents).unwrap();
    format!("{:x}", Sha256::digest(contents.as_bytes()))
}
#[test]
fn receiver_checks_warning_contents_and_sender_can_reproduce_original_spans() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let raw = "\u{feff}TY  - JOUR\r\nT1  - Glazed café panels\r\nDO  - 10.0000/one\r\nDO  - 10.0000/two\\r\n  extra\tword\u{85}\rER  -";
    fs::write(root.join("catalog.ris"), raw).unwrap();
    let flags = ["--ris-source", "cat", "catalog.ris"];
    ok(
        root,
        &[&["review-ids", "--init-decisions", "saved.tsv"][..], &flags].concat(),
    );
    ok(
        root,
        &[
            &[
                "review-ids",
                "--export-reviewed",
                "saved.tsv",
                "review",
                "--asreview-ris",
            ][..],
            &flags,
        ]
        .concat(),
    );
    let dir = root.join("review");
    let original_receipt = fs::read(dir.join("bundle.sha256")).unwrap();
    let pin = seal(&dir);
    assert_eq!(
        fs::read(dir.join("bundle.sha256")).unwrap(),
        original_receipt
    );
    let recv = ["verify-export", "--bundle", "review"];
    let replay = [&recv[..], &["--decisions", "saved.tsv"], &flags].concat();
    assert!(
        ok(root, &[&recv[..], &["--expect-sha256", &pin]].concat())
            .contains("bundle_consistent_without_originals")
    );
    assert!(ok(root, &replay).contains("bundle_reproduced_from_originals_and_sheet"));
    let warning = dir.join("identifier-warnings.tsv");
    let right = fs::read_to_string(&warning).unwrap();
    for changed in [
        right.replace("10.0000/one", "10.0000/two"),
        right.replace("\tcat:1\t", "\tcat:2\t"),
        right.lines().take(2).collect::<Vec<_>>().join("\n") + "\n",
    ] {
        fs::write(&warning, changed).unwrap();
        seal(&dir);
        fails(root, &recv, "identifier-warnings.tsv");
        fails(root, &replay, "identifier-warnings.tsv");
        fails(
            root,
            &[&recv[..], &["--expect-sha256", &pin]].concat(),
            "expected receipt digest",
        );
    }
    fs::remove_file(&warning).unwrap();
    seal(&dir);
    fails(root, &recv, "Missing identifier-warnings.tsv");
    fs::remove_file(dir.join("bundle.sha256")).unwrap();
    fails(root, &recv, "Missing bundle.sha256");
    let legacy = [
        &[
            "verify-export",
            "--legacy-bundle",
            "review",
            "--decisions",
            "saved.tsv",
        ][..],
        &flags,
    ]
    .concat();
    fails(root, &legacy, "Missing identifier-warnings.tsv");
    fs::write(&warning, &right).unwrap();
    assert!(ok(root, &legacy).contains("legacy_payload_reproduced_without_receipt"));
    assert_eq!(fs::read_to_string(root.join("catalog.ris")).unwrap(), raw);
}

#[test]
fn a_self_consistent_replacement_does_not_prove_the_originals() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    fs::write(
        root.join("ledger.ris"),
        "TY  - JOUR\nTI  - Clay sample\nER  -\n",
    )
    .unwrap();
    let flags = ["--ris-source", "one", "ledger.ris"];
    ok(
        root,
        &[&["review-ids", "--init-decisions", "s.tsv"][..], &flags].concat(),
    );
    ok(
        root,
        &[
            &["review-ids", "--export-reviewed", "s.tsv", "out"][..],
            &flags,
        ]
        .concat(),
    );
    let dir = root.join("out");
    let old = fs::read(dir.join("reviewed.ris")).unwrap();
    let new = String::from_utf8(old.clone())
        .unwrap()
        .replace("Clay", "Lime");
    let map = dir.join("mapping.tsv");
    let forged = fs::read_to_string(&map).unwrap().replace(
        &format!("{:x}", Sha256::digest(old)),
        &format!("{:x}", Sha256::digest(new.as_bytes())),
    );
    fs::write(&map, forged).unwrap();
    fs::write(dir.join("reviewed.ris"), new).unwrap();
    seal(&dir);
    assert!(ok(root, &["verify-export", "--bundle", "out"]).contains("without_originals"));
    fails(
        root,
        &[
            &["verify-export", "--bundle", "out", "--decisions", "s.tsv"][..],
            &flags,
        ]
        .concat(),
        "differs",
    );
}

#[test]
fn guided_recovery_requires_a_new_folder_and_preserves_the_expected_receipt() {
    use std::io::Write;
    use std::process::Stdio;

    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let raw =
        "TY  - JOUR\r\nTI  - Shade samples\r\nDO  - 10.0000/tan\r\nDO  - 10.0000/rose\r\nER  -\r\n";
    fs::write(root.join("shelf.ris"), raw).unwrap();
    let flags = ["--ris-source", "shelf", "shelf.ris"];
    ok(
        root,
        &[
            &["review-ids", "--init-decisions", "choices.tsv"][..],
            &flags,
        ]
        .concat(),
    );
    ok(
        root,
        &[
            &[
                "review-ids",
                "--export-reviewed",
                "choices.tsv",
                "received",
                "--asreview-ris",
            ][..],
            &flags,
        ]
        .concat(),
    );
    let received = root.join("received");
    let sheet = fs::read(root.join("choices.tsv")).unwrap();
    let receipt = fs::read(received.join("bundle.sha256")).unwrap();
    let pin = format!("{:x}", Sha256::digest(&receipt));
    let warnings = fs::read(received.join("identifier-warnings.tsv")).unwrap();
    fs::remove_file(received.join("identifier-warnings.tsv")).unwrap();

    let guide = |answers: &str| {
        let mut child = Command::new(env!("CARGO_BIN_EXE_dedup"))
            .current_dir(root)
            .arg("start")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(answers.as_bytes())
            .unwrap();
        child.wait_with_output().unwrap()
    };
    let start = format!(":transfer\nreceived\n{pin}\nrecover\nchoices.tsv\nshelf.ris\n");
    let wrong = guide(&format!("{start}standard\nwrong\nwrite\n"));
    assert_eq!(wrong.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&wrong.stderr).contains("Recovery stopped before publication"));
    assert!(!root.join("wrong").exists());
    let cancel = guide(&format!("{start}asreview\nunused\n:cancel\n"));
    assert!(!cancel.status.success());
    assert!(!root.join("unused").exists());

    let got = guide(&format!(
        "{start}asreview\nreceived\nreceived/child\nchoices.tsv\nshelf.ris\nrecovered\nwrite\n"
    ));
    assert!(
        got.status.success(),
        "{}",
        String::from_utf8_lossy(&got.stderr)
    );
    assert!(String::from_utf8_lossy(&got.stderr).contains("outside the received folder"));
    let recovered = root.join("recovered");
    assert_eq!(fs::read(recovered.join("bundle.sha256")).unwrap(), receipt);
    assert_eq!(
        fs::read(recovered.join("identifier-warnings.tsv")).unwrap(),
        warnings
    );
    assert!(!received.join("identifier-warnings.tsv").exists());
    assert!(!received.join("child").exists());
    assert_eq!(fs::read(root.join("choices.tsv")).unwrap(), sheet);
    assert_eq!(fs::read_to_string(root.join("shelf.ris")).unwrap(), raw);
    let replay = guide(&format!(
        ":transfer\nrecovered\n{pin}\nreplay asreview\nchoices.tsv\nshelf.ris\n"
    ));
    assert!(replay.status.success());
    assert!(
        String::from_utf8_lossy(&replay.stdout)
            .contains("bundle_reproduced_from_originals_and_sheet")
    );
}
