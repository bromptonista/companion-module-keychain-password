//! The real thing on a Mac, so ignored by default:
//!
//! ```sh
//! cargo test --test macos_real -- --ignored --test-threads 1
//! ```
//!
//! - `binary_saves_from_stdin_and_never_prints_it`: the built program, the real Keychain (macOS may ask to allow
//!   it), a canary password through stdin only.
//! - `typed_into_a_secure_text_field`: the helper's own keyboard types a Keychain item into a native
//!   NSSecureTextField with Secure Event Input on (the gate here always confirms: no finger in a test). Needs a
//!   GUI session and Accessibility for whatever runs the test; takes the focus for a few seconds.
#![cfg(target_os = "macos")]

use mh_credential::{Error, Gate, Store, SystemStore};
use mh_credential_helper::{Command, code, mac, run};
use std::io::{BufRead, BufReader, Write};
use std::process::Stdio;

// canaries, not secrets: capitals, accents, symbols and a space
const PASSWORD: &str = "Canary-Companion é@#$x 9";

fn helper(args: &[&str], stdin: Option<&str>) -> (i32, String, String) {
    let mut child = std::process::Command::new(env!("CARGO_BIN_EXE_mh-credential-helper"))
        .args(args)
        .stdin(if stdin.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    if let Some(text) = stdin {
        child.stdin.take().unwrap().write_all(text.as_bytes()).unwrap();
    }
    let out = child.wait_with_output().unwrap();
    let text = |b: Vec<u8>| String::from_utf8(b).unwrap();
    (out.status.code().unwrap(), text(out.stdout), text(out.stderr))
}

#[test]
#[ignore = "the real Keychain: run with --ignored on a Mac"]
fn binary_saves_from_stdin_and_never_prints_it() {
    let name = format!("itest-{}", std::process::id());
    let printed = |out: &(i32, String, String)| out.1.contains(PASSWORD) || out.2.contains(PASSWORD);

    let saved = helper(&["save", &name, "--stdin"], Some(&format!("{PASSWORD}\n")));
    assert_eq!(saved.0, code::OK, "{}", saved.2);
    assert!(!printed(&saved));
    let store = SystemStore::new(mh_credential_helper::SERVICE);
    assert_eq!(
        store.get(&name).unwrap().as_str(),
        PASSWORD,
        "kept exactly, less the line end"
    );

    let has = helper(&["has", &name], None);
    assert_eq!(has.0, code::OK);
    assert!(!printed(&has));

    let usage = helper(&["save", &name, PASSWORD], None);
    assert_eq!(usage.0, code::USAGE, "a password on the command line is refused");
    assert!(!printed(&usage));

    let forgotten = helper(&["forget", &name], None);
    assert_eq!(forgotten.0, code::OK);
    assert_eq!(helper(&["has", &name], None).0, code::NOT_SAVED);
    assert_eq!(
        helper(&["type", &name, "tab"], None).0,
        code::NOT_SAVED,
        "nothing saved: no prompt"
    );
}

struct Yes;
impl Gate for Yes {
    fn confirm(&self, _: &str) -> Result<(), Error> {
        Ok(())
    }
}

#[test]
#[ignore = "drives the real keyboard and Keychain: run with --ignored on a Mac"]
fn typed_into_a_secure_text_field() {
    let dir = std::env::temp_dir().join("mh-credential-helper-itest");
    std::fs::create_dir_all(&dir).unwrap();
    let app = dir.join("secure_field");
    let src = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/secure_field.swift");
    let built = std::process::Command::new("swiftc")
        .args(["-O", src, "-o"])
        .arg(&app)
        .status()
        .expect("swiftc");
    assert!(built.success(), "swiftc failed");

    let clipboard = || {
        std::process::Command::new("pbpaste")
            .output()
            .map(|o| o.stdout)
            .unwrap_or_default()
    };
    let clip_before = clipboard();
    let store = SystemStore::new("mh-credential-helper integration test");
    store.set("itest", PASSWORD).unwrap();

    let mut field = std::process::Command::new(&app)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut lines = BufReader::new(field.stdout.take().unwrap()).lines();
    let ready = lines.next().unwrap().unwrap();
    assert!(
        ready.starts_with("READY secureInput=true"),
        "the secure field has the focus: {ready}"
    );

    let (code, line) = run(
        Command::Type {
            name: "itest".into(),
            after: mh_credential::After::Return,
        },
        &Yes,
        &store,
        &mut mac::Keys::open,
        &|_, _| unreachable!(),
    );
    let result = lines.next().unwrap().unwrap();
    let _ = field.wait();
    store.set("itest", "").unwrap();

    assert_eq!(code, code::OK, "{line}");
    assert!(!line.contains(PASSWORD));
    assert_eq!(clipboard(), clip_before, "the clipboard is not touched");
    assert_eq!(result, format!("RESULT[return] secureInput=false value=<{PASSWORD}>"));
}
