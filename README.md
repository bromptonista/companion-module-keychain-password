# companion-module-keychain-password

A [Bitfocus Companion](https://bitfocus.io/companion) connection module: a button asks for Touch ID, then types a
password from the macOS Keychain into the field in front. User help: [companion/HELP.md](companion/HELP.md).

- `src/`: the module (TypeScript). It hands the helper a name and a key, and logs the outcome.
- `helper/`: `mh-credential-helper` (Rust), which does everything with the password in it: Touch ID, the Keychain,
  typing, the save dialog. Built on [`mh-credential`](https://github.com/bromptonista/hubdeck/tree/credential-keys/crates/mh-credential),
  shared with HubDeck and the OpenDeck MasterHUB plugin.

```sh
corepack yarn install
corepack yarn build:helper   # cargo build --release, into bin/
corepack yarn build
corepack yarn test           # the module, with a fake helper
(cd helper && cargo test)    # the helper
(cd helper && cargo test --test macos_real -- --ignored --test-threads 1)   # real Keychain and a secure field
corepack yarn package        # pkg/ and the .tgz, helper included
```

The helper is built for the Mac that builds it (Apple silicon here).
