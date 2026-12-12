## Keychain Password

macOS only. A button asks for **Touch ID** (or your login password), then types a password saved in the macOS
Keychain into the field in front. No clipboard, and it works in password fields.

The password is never kept in Companion: not in its settings, exports, buttons or logs. Companion keeps only the
password's **name**.

### Set up

1. Add this connection. Companion needs **Accessibility** to type: System Settings › Privacy & Security ›
   Accessibility, then allow Companion (when Companion runs from source: the Terminal or Node that runs it).
2. Put **Save password** on a button (name e.g. `login`) and press it. A macOS dialog asks for the password; it
   goes straight into the Keychain (service `Companion credentials`, account = the name). Save an empty field to
   forget it. You can remove the button afterwards.
3. Put **Type password (Touch ID)** with the same name on the button you use to log in. Pick **Then press**:
   nothing, Tab or Return.

### Actions

- **Type password (Touch ID)**: name, then a key to press. Cancelling Touch ID types nothing. One prompt at a time:
  a press while a prompt is up does nothing.
- **Save password**: opens the dialog for that name.
- **Forget password**: deletes it from the Keychain.

### Good to know

- Touch ID is asked by this module's helper program, not tied to the Keychain item by macOS (that needs a signed
  app). The item is guarded like any other in your login keychain: another program must ask before reading it.
- The helper isn't signed by a developer, so after an update of this module macOS may ask once to let
  `mh-credential-helper` use its Keychain item: choose Always Allow.
- Safari's AutoFill can take the focus from a login form before the password arrives: click into the field
  first.
- The log says what happened (typed, cancelled, nothing saved, no Accessibility), never the password.
