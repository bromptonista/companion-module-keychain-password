//! What Companion's Password actions run. Companion hands over only a name and a key; everything with the
//! password in it happens in this process: Touch ID, reading the Keychain, typing, wiping. The password never
//! goes through Companion, a command line, the environment, a log or the clipboard.
//!
//! ```text
//! mh-credential-helper type <name> [tab|return]   Touch ID, then type the saved password (and the key)
//! mh-credential-helper save <name> [--stdin]      ask for the password in a dialog (or read stdin) and save it;
//!                                                 an empty one forgets it
//! mh-credential-helper has <name>                 exit 0 when a password is saved, 3 when not
//! mh-credential-helper forget <name>              delete the saved password
//! ```
//!
//! What it prints (on stderr) never holds the password; the exit code says what happened (`code`).

use mh_credential::{After, Error, Gate, Store, Typer, valid_name};
use zeroize::Zeroizing;

/// The Keychain service the passwords are kept under, one item per name.
pub const SERVICE: &str = "Companion credentials";

/// What the Touch ID prompt says the program wants to do.
pub const REASON: &str = "type a saved password";

/// Exit codes, for the Companion module.
pub mod code {
    pub const OK: i32 = 0;
    pub const FAILED: i32 = 1;
    /// Touch ID cancelled or refused.
    pub const NOT_CONFIRMED: i32 = 2;
    pub const NOT_SAVED: i32 = 3;
    /// The save dialog was cancelled.
    pub const CANCELLED: i32 = 4;
    /// Keys can't be sent: no Accessibility permission.
    pub const NO_TYPING: i32 = 5;
    pub const USAGE: i32 = 64;
}

#[derive(Debug, PartialEq)]
pub enum Command {
    Type { name: String, after: After },
    Save { name: String, stdin: bool },
    Has { name: String },
    Forget { name: String },
}

pub const USAGE: &str =
    "usage: mh-credential-helper type <name> [tab|return] | save <name> [--stdin] | has <name> | forget <name>";

/// Reads the arguments (without the program's name). Names are checked here, before anything else runs.
pub fn parse(args: &[String]) -> Result<Command, String> {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let name = |n: &str| {
        if valid_name(n) {
            Ok(n.to_string())
        } else {
            Err(format!("{}: names are 1-64 letters, digits, - or _", Error::BadName))
        }
    };
    match args.as_slice() {
        ["type", n] => Ok(Command::Type {
            name: name(n)?,
            after: After::Nothing,
        }),
        ["type", n, key @ ("tab" | "return")] => Ok(Command::Type {
            name: name(n)?,
            after: After::from_param(key),
        }),
        ["save", n] => Ok(Command::Save {
            name: name(n)?,
            stdin: false,
        }),
        ["save", n, "--stdin"] => Ok(Command::Save {
            name: name(n)?,
            stdin: true,
        }),
        ["has", n] => Ok(Command::Has { name: name(n)? }),
        ["forget", n] => Ok(Command::Forget { name: name(n)? }),
        _ => Err(USAGE.into()),
    }
}

/// Where a new password comes from: the dialog or stdin. `None`: cancelled.
pub type Ask<'a> = &'a dyn Fn(&str, bool) -> Result<Option<Zeroizing<String>>, String>;

/// Makes the keyboard when a password is about to be typed; `Err`: keys can't be sent.
pub type Keyboard<'a> = &'a mut dyn FnMut() -> Result<Box<dyn Typer>, String>;

/// Runs one command: the exit code and a line for stderr (never with the password in it).
pub fn run(command: Command, gate: &dyn Gate, store: &dyn Store, keyboard: Keyboard, ask: Ask) -> (i32, String) {
    match command {
        Command::Type { name, after } => {
            // nothing to type: say so without a prompt (type_credential checks too, but the keyboard comes first)
            if !store.has(&name) {
                return (code::NOT_SAVED, Error::NotSaved.to_string());
            }
            let mut typer = match keyboard() {
                Ok(t) => t,
                Err(e) => return (code::NO_TYPING, e),
            };
            match mh_credential::type_credential(gate, store, &mut *typer, &name, after, REASON) {
                Ok(()) => (code::OK, "typed".into()),
                Err(Error::NotConfirmed) => (code::NOT_CONFIRMED, Error::NotConfirmed.to_string()),
                Err(Error::NotSaved) => (code::NOT_SAVED, Error::NotSaved.to_string()),
                Err(e) => (code::FAILED, e.to_string()),
            }
        }
        Command::Save { name, stdin } => match ask(&name, stdin) {
            Ok(None) => (code::CANCELLED, "not saved: cancelled".into()),
            Ok(Some(password)) => {
                let forget = password.is_empty();
                match store.set(&name, &password) {
                    Ok(()) if forget => (code::OK, "forgotten".into()),
                    Ok(()) => (code::OK, "saved".into()),
                    Err(e) => (code::FAILED, e.to_string()),
                }
            }
            Err(e) => (code::FAILED, e),
        },
        Command::Has { name } => {
            if store.has(&name) {
                (code::OK, "saved".into())
            } else {
                (code::NOT_SAVED, Error::NotSaved.to_string())
            }
        }
        Command::Forget { name } => match store.set(&name, "") {
            Ok(()) => (code::OK, "forgotten".into()),
            Err(e) => (code::FAILED, e.to_string()),
        },
    }
}

/// A password read from a pipe: the text as it came, less one line ending.
pub fn strip_line_end(mut text: Zeroizing<String>) -> Zeroizing<String> {
    if text.ends_with('\n') {
        text.pop();
        if text.ends_with('\r') {
            text.pop();
        }
    }
    text
}

#[cfg(target_os = "macos")]
pub mod mac {
    //! The real keyboard and the save dialog.

    use super::*;
    use std::io::Read;

    /// Types with enigo: the whole text in one event (key by key loses capitals and accents), then a key.
    pub struct Keys(enigo::Enigo);

    impl Keys {
        /// Fails without Accessibility for the app that started this program (keys would be dropped).
        pub fn open() -> Result<Box<dyn Typer>, String> {
            enigo::Enigo::new(&enigo::Settings::default())
                .map(|e| Box::new(Keys(e)) as Box<dyn Typer>)
                .map_err(|e| {
                    format!(
                        "cannot type ({e}): allow Companion in System Settings > Privacy & Security > Accessibility"
                    )
                })
        }
    }

    impl Typer for Keys {
        fn text(&mut self, text: &str) -> Result<(), Error> {
            // enigo's errors are fixed words, but say nothing anyway: the password is in this call
            enigo::Keyboard::text(&mut self.0, text).map_err(|_| Error::Typing)
        }

        fn press(&mut self, key: After) -> Result<(), Error> {
            let key = match key {
                After::Tab => enigo::Key::Tab,
                After::Return => enigo::Key::Return,
                After::Nothing => return Ok(()),
            };
            enigo::Keyboard::key(&mut self.0, key, enigo::Direction::Click).map_err(|_| Error::Typing)
        }
    }

    /// The new password: from stdin, or from a dialog with a hidden field (`osascript`, whose answer comes back
    /// through a pipe). `None` when the dialog is cancelled.
    pub fn ask(name: &str, stdin: bool) -> Result<Option<Zeroizing<String>>, String> {
        if stdin {
            let mut text = Zeroizing::new(String::new());
            std::io::stdin()
                .read_to_string(&mut text)
                .map_err(|e| format!("cannot read stdin: {e}"))?;
            return Ok(Some(strip_line_end(text)));
        }
        // the name is checked (letters, digits, - and _), so it can't break out of the quotes
        let script = format!(
            "display dialog \"Password for “{name}”. Companion's Password key types it after Touch ID. \
             Leave it empty to forget it.\" default answer \"\" with hidden answer with title \"Companion: \
             save password\" buttons {{\"Cancel\", \"Save\"}} default button \"Save\" cancel button \"Cancel\"\n\
             text returned of result"
        );
        let out = std::process::Command::new("/usr/bin/osascript")
            .args(["-e", &script])
            .stdin(std::process::Stdio::null())
            .output()
            .map_err(|e| format!("cannot show the dialog: {e}"))?;
        let stdout = Zeroizing::new(out.stdout);
        if !out.status.success() {
            return Ok(None); // Cancel (-128), or no dialog: nothing saved either way
        }
        let text = String::from_utf8(stdout.to_vec()).map_err(|_| "the password is not valid text".to_string())?;
        Ok(Some(strip_line_end(Zeroizing::new(text))))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::rc::Rc;

    const CANARY: &str = "Canary-Helper é@#$x 9";

    #[derive(Default)]
    struct Memory(RefCell<HashMap<String, String>>);
    impl Store for Memory {
        fn get(&self, name: &str) -> Result<Zeroizing<String>, Error> {
            self.0
                .borrow()
                .get(name)
                .map(|p| Zeroizing::new(p.clone()))
                .ok_or(Error::NotSaved)
        }
        fn set(&self, name: &str, password: &str) -> Result<(), Error> {
            if password.is_empty() {
                self.0.borrow_mut().remove(name);
            } else {
                self.0.borrow_mut().insert(name.into(), password.into());
            }
            Ok(())
        }
        fn has(&self, name: &str) -> bool {
            self.0.borrow().contains_key(name)
        }
    }

    struct Answer(Result<(), Error>);
    impl Gate for Answer {
        fn confirm(&self, _: &str) -> Result<(), Error> {
            self.0.clone()
        }
    }

    /// What was typed, shared with the test after the typer is gone.
    #[derive(Clone, Default)]
    struct Typed(Rc<RefCell<(Vec<String>, Vec<After>)>>);
    impl Typer for Typed {
        fn text(&mut self, text: &str) -> Result<(), Error> {
            self.0.borrow_mut().0.push(text.into());
            Ok(())
        }
        fn press(&mut self, key: After) -> Result<(), Error> {
            self.0.borrow_mut().1.push(key);
            Ok(())
        }
    }

    fn args(s: &str) -> Vec<String> {
        s.split(' ').map(String::from).collect()
    }

    fn dialog(answer: Option<&'static str>) -> impl Fn(&str, bool) -> Result<Option<Zeroizing<String>>, String> {
        move |_, _| Ok(answer.map(|a| Zeroizing::new(a.to_string())))
    }

    #[test]
    fn arguments() {
        assert_eq!(
            parse(&args("type c1")),
            Ok(Command::Type {
                name: "c1".into(),
                after: After::Nothing
            })
        );
        assert_eq!(
            parse(&args("type c1 tab")),
            Ok(Command::Type {
                name: "c1".into(),
                after: After::Tab
            })
        );
        assert_eq!(
            parse(&args("save c-1_x --stdin")),
            Ok(Command::Save {
                name: "c-1_x".into(),
                stdin: true
            })
        );
        assert_eq!(parse(&args("forget c1")), Ok(Command::Forget { name: "c1".into() }));
        for bad in [
            "type",
            "type ../x",
            "type c1 enter",
            "save c1 secret",
            "has a\"b",
            "list",
            "type c1 tab x",
        ] {
            assert!(parse(&args(bad)).is_err(), "{bad}");
        }
    }

    #[test]
    fn saved_then_typed_once_and_never_printed() {
        let store = Memory::default();
        let (code, line) = run(
            Command::Save {
                name: "c1".into(),
                stdin: false,
            },
            &Answer(Ok(())),
            &store,
            &mut || unreachable!(),
            &dialog(Some(CANARY)),
        );
        assert_eq!((code, line.as_str()), (code::OK, "saved"));

        let typed = Typed::default();
        let t = typed.clone();
        let mut keyboard = move || Ok(Box::new(t.clone()) as Box<dyn Typer>);
        let (code, line) = run(
            Command::Type {
                name: "c1".into(),
                after: After::Return,
            },
            &Answer(Ok(())),
            &store,
            &mut keyboard,
            &dialog(None),
        );
        assert_eq!(code, code::OK);
        assert!(!line.contains(CANARY));
        assert_eq!(typed.0.borrow().0, [CANARY]);
        assert_eq!(typed.0.borrow().1, [After::Return]);
    }

    #[test]
    fn refused_or_unsaved_types_nothing() {
        let store = Memory::default();
        store.set("c1", CANARY).unwrap();
        let typed = Typed::default();
        let t = typed.clone();
        let mut keyboard = move || Ok(Box::new(t.clone()) as Box<dyn Typer>);
        let (code, line) = run(
            Command::Type {
                name: "c1".into(),
                after: After::Tab,
            },
            &Answer(Err(Error::NotConfirmed)),
            &store,
            &mut keyboard,
            &dialog(None),
        );
        assert_eq!(code, code::NOT_CONFIRMED);
        assert!(!line.contains(CANARY));
        let (code, _) = run(
            Command::Type {
                name: "c2".into(),
                after: After::Tab,
            },
            &Answer(Ok(())),
            &store,
            &mut keyboard,
            &dialog(None),
        );
        assert_eq!(code, code::NOT_SAVED);
        assert!(typed.0.borrow().0.is_empty() && typed.0.borrow().1.is_empty());
    }

    #[test]
    fn no_accessibility_asks_nothing() {
        let store = Memory::default();
        store.set("c1", CANARY).unwrap();
        let asked = RefCell::new(0);
        struct Counting<'a>(&'a RefCell<u32>);
        impl Gate for Counting<'_> {
            fn confirm(&self, _: &str) -> Result<(), Error> {
                *self.0.borrow_mut() += 1;
                Ok(())
            }
        }
        let (code, _) = run(
            Command::Type {
                name: "c1".into(),
                after: After::Nothing,
            },
            &Counting(&asked),
            &store,
            &mut || Err("no Accessibility".into()),
            &dialog(None),
        );
        assert_eq!(code, code::NO_TYPING);
        assert_eq!(*asked.borrow(), 0, "no Touch ID prompt when nothing could be typed");
    }

    #[test]
    fn cancelled_empty_and_forget() {
        let store = Memory::default();
        store.set("c1", CANARY).unwrap();
        let save = |answer| {
            run(
                Command::Save {
                    name: "c1".into(),
                    stdin: false,
                },
                &Answer(Ok(())),
                &store,
                &mut || unreachable!(),
                &dialog(answer),
            )
        };
        assert_eq!(save(None).0, code::CANCELLED);
        assert!(store.has("c1"), "a cancelled dialog keeps the old password");
        assert_eq!(save(Some("")), (code::OK, "forgotten".to_string()));
        assert!(!store.has("c1"));
        store.set("c1", CANARY).unwrap();
        let ok = run(
            Command::Forget { name: "c1".into() },
            &Answer(Ok(())),
            &store,
            &mut || unreachable!(),
            &dialog(None),
        );
        assert_eq!(ok.0, code::OK);
        let has = run(
            Command::Has { name: "c1".into() },
            &Answer(Ok(())),
            &store,
            &mut || unreachable!(),
            &dialog(None),
        );
        assert_eq!(has.0, code::NOT_SAVED);
    }

    #[test]
    fn line_endings() {
        let s = |t: &str| strip_line_end(Zeroizing::new(t.into())).to_string();
        assert_eq!(s("pw\n"), "pw");
        assert_eq!(s("pw\r\n"), "pw");
        assert_eq!(s("pw \n\n"), "pw \n");
        assert_eq!(s(" pw "), " pw ");
    }
}
