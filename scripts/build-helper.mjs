// Builds the Rust helper for this Mac and puts it in bin/, where the module finds it in development and the
// package step picks it up (build-config.cjs).
import { execFileSync } from 'node:child_process'
import { copyFileSync, chmodSync, mkdirSync } from 'node:fs'

if (process.platform !== 'darwin') throw new Error('The helper is macOS only')
execFileSync('cargo', ['build', '--release', '--locked'], { cwd: 'helper', stdio: 'inherit' })
mkdirSync('bin', { recursive: true })
copyFileSync('helper/target/release/mh-credential-helper', 'bin/mh-credential-helper')
chmodSync('bin/mh-credential-helper', 0o755)
console.log('bin/mh-credential-helper')
