import { InstanceBase, InstanceStatus, type SomeCompanionConfigField } from '@companion-module/base'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import { UpdateActions, type ActionsSchema } from './actions.js'
import { describe, findHelper, Helper } from './helper.js'

export type ModuleConfig = Record<string, never>

export type ModuleSchema = {
	config: ModuleConfig
	secrets: undefined
	actions: ActionsSchema
	feedbacks: Record<string, never>
	variables: Record<string, never>
}

export const UpgradeScripts = []

export default class ModuleInstance extends InstanceBase<ModuleSchema> {
	#helper: Helper | undefined

	constructor(internal: unknown) {
		super(internal)
	}

	async init(_config: ModuleConfig): Promise<void> {
		this.updateActions()
		if (process.platform !== 'darwin') {
			this.updateStatus(InstanceStatus.BadConfig, 'macOS only')
			return
		}
		const program = findHelper(path.dirname(fileURLToPath(import.meta.url)))
		if (!program) {
			this.updateStatus(InstanceStatus.UnknownError, 'the helper program is missing from the module')
			return
		}
		this.#helper = new Helper(program)
		this.updateStatus(InstanceStatus.Ok)
	}

	async destroy(): Promise<void> {
		this.#helper = undefined
	}

	async configUpdated(_config: ModuleConfig): Promise<void> {}

	getConfigFields(): SomeCompanionConfigField[] {
		return [
			{
				type: 'static-text',
				id: 'info',
				width: 12,
				label: 'Passwords',
				value:
					'Saved in the macOS Keychain (service "Companion credentials"), never in Companion. Use "Save password" ' +
					'to set one, then "Type password" on a key. Companion needs Accessibility (System Settings > Privacy & ' +
					'Security) to type.',
			},
		]
	}

	updateActions(): void {
		UpdateActions(this)
	}

	/** Runs the helper for an action and logs what happened (never the password: this side doesn't have it). */
	async runHelper(action: 'type' | 'save' | 'forget', name: string, args: string[], limitMs: number): Promise<void> {
		if (!this.#helper) {
			this.log('warn', 'the Password actions work on macOS only, with the helper program in the module')
			return
		}
		const outcome = await this.#helper.run(args, limitMs)
		if (!outcome) {
			this.log('info', `${name}: ignored, a password prompt is already up`)
			return
		}
		const [level, text] = describe(action, name, outcome)
		this.log(level, text)
	}
}
