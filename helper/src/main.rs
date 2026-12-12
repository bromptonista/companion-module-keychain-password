//! `mh-credential-helper`: see the library (src/lib.rs) for the commands.

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let command = match mh_credential_helper::parse(&args) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(mh_credential_helper::code::USAGE);
        }
    };
    #[cfg(target_os = "macos")]
    let (code, line) = {
        use mh_credential_helper::mac;
        let store = mh_credential::SystemStore::new(mh_credential_helper::SERVICE);
        mh_credential_helper::run(
            command,
            &mh_credential::TouchId,
            &store,
            &mut mac::Keys::open,
            &mac::ask,
        )
    };
    #[cfg(not(target_os = "macos"))]
    let (code, line) = {
        let _ = command;
        (mh_credential_helper::code::FAILED, "macOS only".to_string())
    };
    eprintln!("{line}");
    std::process::exit(code);
}
