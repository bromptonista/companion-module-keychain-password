// Runs the helper program (helper/, Rust), which does everything with the password in it: Touch ID, the Keychain,
// typing, the save dialog. This side only ever hands it a name and a key, and reads back an exit code and one line
// that never holds the password. No password passes through Companion, a command line, the environment or a log.

import { spawn } from 'node:child_process'
import { accessSync, constants } from 'node:fs'
import path from 'node:path'

export const PROGRAM = 'mh-credential-helper'

/** Names of saved passwords: what the helper accepts. */
export const NAME_PATTERN = /^[A-Za-z0-9_-]{1,64}$/

export type After = '' | 'tab' | 'return'

/** The helper's exit codes (helper/src/lib.rs). */
export const Code = {
	OK: 0,
	FAILED: 1,
	NOT_CONFIRMED: 2,
	NOT_SAVED: 3,
	CANCELLED: 4,
	NO_TYPING: 5,
	USAGE: 64,
} as const

export interface Outcome {
	code: number
	/** For the log: the helper's last line, or why it didn't run. */
	message: string
}

/** Touch ID gives up after 60 s; a dialog waits for the user. Past these the helper is stopped. */
export const TYPE_LIMIT_MS = 90_000
export const SAVE_LIMIT_MS = 300_000

/** The helper next to the module's code (a package) or in bin/ (a checkout); undefined when there's none. */
export function findHelper(codeDir: string): string | undefined {
	for (const candidate of [path.join(codeDir, PROGRAM), path.join(codeDir, '..', 'bin', PROGRAM)]) {
		try {
			accessSync(candidate, constants.X_OK)
			return candidate
		} catch {
			// next
		}
	}
	return undefined
}

export function typeArgs(name: string, after: After): string[] {
	return after ? ['type', name, after] : ['type', name]
}

/** Runs one helper at a time: a press while Touch ID or the save dialog is up does nothing. */
export class Helper {
	readonly #program: string
	#busy = false

	constructor(program: string) {
		this.#program = program
	}

	get busy(): boolean {
		return this.#busy
	}

	/** The outcome, or undefined when another one is running. */
	async run(args: string[], limitMs: number): Promise<Outcome | undefined> {
		if (this.#busy) return undefined
		if (!NAME_PATTERN.test(args[1] ?? '')) {
			return { code: Code.USAGE, message: 'names are 1-64 letters, digits, - or _' }
		}
		this.#busy = true
		try {
			return await this.#spawn(args, limitMs)
		} finally {
			this.#busy = false
		}
	}

	async #spawn(args: string[], limitMs: number): Promise<Outcome> {
		return new Promise((resolve) => {
			// stdin closed: the helper reads a password from stdin only when told to (--stdin), never from here
			let child: ReturnType<typeof spawn>
			try {
				child = spawn(this.#program, args, { stdio: ['ignore', 'ignore', 'pipe'] })
			} catch (e) {
				// Node's permission model refuses at once when the manifest lacks the child-process permission
				resolve({ code: Code.FAILED, message: `cannot run the helper: ${(e as Error).message}` })
				return
			}
			const stderrStream = child.stderr
			if (!stderrStream) {
				child.kill('SIGTERM')
				resolve({ code: Code.FAILED, message: 'cannot read the helper' })
				return
			}
			let stderr = ''
			stderrStream.setEncoding('utf8')
			stderrStream.on('data', (chunk: string) => {
				if (stderr.length < 4096) stderr += chunk
			})
			let done = false
			const finish = (outcome: Outcome) => {
				if (done) return
				done = true
				clearTimeout(timer)
				resolve(outcome)
			}
			// past its limit: stopped, and done with now (not when whatever it started lets go of its output)
			const timer = setTimeout(() => {
				child.kill('SIGTERM')
				finish({ code: Code.FAILED, message: `stopped after ${limitMs / 1000} s` })
			}, limitMs)
			child.on('error', (e) => finish({ code: Code.FAILED, message: `cannot run the helper: ${e.message}` }))
			child.on('close', (code, signal) => {
				const last = stderr.trim().split('\n').pop() ?? ''
				finish(
					signal ? { code: Code.FAILED, message: `stopped (${signal})` } : { code: code ?? Code.FAILED, message: last },
				)
			})
		})
	}
}

/** What to log for an outcome: level and text. */
export function describe(action: 'type' | 'save' | 'forget', name: string, o: Outcome): ['info' | 'warn', string] {
	switch (o.code) {
		case Code.OK:
			return ['info', `${name}: ${o.message || 'done'}`]
		case Code.NOT_CONFIRMED:
			return ['info', `${name}: not typed (Touch ID cancelled)`]
		case Code.NOT_SAVED:
			return ['warn', `${name}: no password saved; use the "Save password" action first`]
		case Code.CANCELLED:
			return ['info', `${name}: not saved (cancelled)`]
		case Code.NO_TYPING:
			return ['warn', `${name}: ${o.message}`]
		default:
			return ['warn', `${name}: ${action} failed: ${o.message}`]
	}
}
