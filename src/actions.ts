import type ModuleInstance from './main.js'
import { NAME_PATTERN, SAVE_LIMIT_MS, TYPE_LIMIT_MS, typeArgs, type After } from './helper.js'

export type ActionsSchema = {
	type_password: { options: { name: string; after: After } }
	save_password: { options: { name: string } }
	forget_password: { options: { name: string } }
}

const nameField = {
	id: 'name',
	type: 'textinput',
	label: 'Password name',
	description: 'Which saved password: letters, digits, - and _. Only the name is kept in Companion.',
	default: 'login',
	regex: NAME_PATTERN.toString(),
} as const

export function UpdateActions(self: ModuleInstance): void {
	self.setActionDefinitions({
		type_password: {
			name: 'Type password (Touch ID)',
			description: 'Asks for Touch ID, then types the saved password into the field in front, without the clipboard',
			options: [
				nameField,
				{
					id: 'after',
					type: 'dropdown',
					label: 'Then press',
					default: '',
					choices: [
						{ id: '', label: 'Nothing' },
						{ id: 'tab', label: 'Tab' },
						{ id: 'return', label: 'Return' },
					],
				},
			],
			callback: async (event) => {
				const after: After =
					event.options.after === 'tab' || event.options.after === 'return' ? event.options.after : ''
				await self.runHelper('type', event.options.name, typeArgs(event.options.name, after), TYPE_LIMIT_MS)
			},
		},
		save_password: {
			name: 'Save password',
			description:
				'Opens a macOS dialog to type the password into; it goes straight into the Keychain. Leave it empty to forget it.',
			options: [nameField],
			callback: async (event) => {
				await self.runHelper('save', event.options.name, ['save', event.options.name], SAVE_LIMIT_MS)
			},
		},
		forget_password: {
			name: 'Forget password',
			description: 'Deletes the saved password from the Keychain',
			options: [nameField],
			callback: async (event) => {
				await self.runHelper('forget', event.options.name, ['forget', event.options.name], TYPE_LIMIT_MS)
			},
		},
	})
}
