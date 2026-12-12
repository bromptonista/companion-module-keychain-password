// The module's side of the Password actions, with a fake helper: what it's given (only a name and a key), one at
// a time, and what's logged. The real helper is tested in helper/ (cargo test).
import { strict as assert } from 'node:assert'
import { chmodSync, mkdtempSync, readFileSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import path from 'node:path'
import { test } from 'node:test'
import { Code, describe, findHelper, Helper, typeArgs } from '../src/helper.ts'

const CANARY = 'Canary-Module é@#$x 9'

/** A fake helper: records its arguments and stdin, sleeps, prints a line, exits with a code. */
function fake(code: number, line: string, sleepS = 0): { program: string; log: string } {
	const dir = mkdtempSync(path.join(tmpdir(), 'kp-'))
	const log = path.join(dir, 'calls')
	const program = path.join(dir, 'mh-credential-helper')
	writeFileSync(
		program,
		`#!/bin/sh\nprintf '%s\\n' "$*" >> '${log}'\ncat >> '${log}.stdin' 2>/dev/null\nsleep ${sleepS}\necho '${line}' >&2\nexit ${code}\n`,
	)
	chmodSync(program, 0o755)
	return { program, log }
}

void test('a press hands over only the name and the key', async () => {
	const { program, log } = fake(Code.OK, 'typed')
	const outcome = await new Helper(program).run(typeArgs('login', 'tab'), 5000)
	assert.deepEqual(outcome, { code: Code.OK, message: 'typed' })
	assert.equal(readFileSync(log, 'utf8'), 'type login tab\n')
	assert.equal(readFileSync(`${log}.stdin`, 'utf8'), '', 'nothing on stdin')
	assert.deepEqual(typeArgs('login', ''), ['type', 'login'])
})

void test('one at a time: a press while a prompt is up does nothing', async () => {
	const { program, log } = fake(Code.OK, 'typed', 1)
	const helper = new Helper(program)
	const first = helper.run(typeArgs('a', ''), 5000)
	assert.equal(helper.busy, true)
	assert.equal(await helper.run(typeArgs('b', ''), 5000), undefined)
	assert.equal((await first)?.code, Code.OK)
	assert.equal(helper.busy, false)
	assert.equal(readFileSync(log, 'utf8'), 'type a\n')
})

void test('bad names never reach the helper', async () => {
	const { program, log } = fake(Code.OK, 'typed')
	for (const name of ['', '../x', 'a b', CANARY, 'x'.repeat(65)]) {
		const outcome = await new Helper(program).run(['type', name], 5000)
		assert.equal(outcome?.code, Code.USAGE)
		assert.ok(!outcome?.message.includes(CANARY))
	}
	assert.throws(() => readFileSync(log), 'not run at all')
})

void test('a helper past its limit is stopped', async () => {
	const { program } = fake(Code.OK, 'typed', 5)
	const outcome = await new Helper(program).run(typeArgs('slow', ''), 300)
	assert.equal(outcome?.code, Code.FAILED)
	assert.match(outcome?.message ?? '', /stopped/)
})

void test('what gets logged', () => {
	assert.deepEqual(describe('type', 'login', { code: Code.OK, message: 'typed' }), ['info', 'login: typed'])
	assert.equal(describe('type', 'login', { code: Code.NOT_CONFIRMED, message: '' })[0], 'info')
	assert.match(describe('type', 'login', { code: Code.NOT_SAVED, message: '' })[1], /Save password/)
	assert.equal(describe('save', 'login', { code: Code.CANCELLED, message: '' })[1], 'login: not saved (cancelled)')
	assert.equal(
		describe('type', 'login', { code: Code.NO_TYPING, message: 'allow Companion' })[1],
		'login: allow Companion',
	)
})

void test('the helper is found next to the code or in bin/', () => {
	const root = mkdtempSync(path.join(tmpdir(), 'kp-root-'))
	const { program } = fake(0, '')
	assert.equal(findHelper(root), undefined)
	writeFileSync(path.join(root, 'mh-credential-helper'), readFileSync(program))
	chmodSync(path.join(root, 'mh-credential-helper'), 0o755)
	assert.equal(findHelper(root), path.join(root, 'mh-credential-helper'))
})
