import type { Scenario } from './engine'

const sources = import.meta.glob<string>('../../examples/*.qvm', { query: '?raw', import: 'default', eager: true })
const scenarios = import.meta.glob<Scenario>('../../examples/*.json', { import: 'default', eager: true })

export interface Example { id: string; title: string; about: string; source: string; scenario: Scenario }

const order = ['vault', 'approval', 'multisig', 'migrate', 'oracle', 'counter', 'fibonacci', 'rollback']

/** The first comment line of a contract is its title and the next few say what it does. */
export const EXAMPLES: Example[] = order.map((id) => {
  const source = sources[`../../examples/${id}.qvm`]
  const comments = source.split('\n').map((l) => /^; ?(.*)/.exec(l)?.[1])
  const end = comments.findIndex((c, i) => i > 0 && !c)
  return { id, source, title: comments[0] ?? id, about: comments.slice(1, end).join(' '), scenario: scenarios[`../../examples/${id}.json`] }
})
