// The helper program (helper/, Rust) does everything with the password in it: Touch ID, the Keychain, typing.
// `yarn build:helper` puts it in bin/; the package carries it next to main.js.
module.exports = {
	extraFiles: ['bin/mh-credential-helper'],
}
