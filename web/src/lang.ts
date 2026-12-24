export type Kind = 'comment' | 'string' | 'directive' | 'account' | 'number' | 'label' | 'crypto' | 'op' | 'name' | 'plain'
export interface Token { text: string; kind: Kind }

const PATTERN = /(;.*)|("[^"]*"?)|(\.\w+)|(@\w+)|(\d\w*)|([A-Za-z_]\w*)|(\s+|.)/g

/** Splits one line of `.qvm` source for colouring. The assembler does its own parsing. */
export function tokenize(line: string): Token[] {
  let head = true
  return Array.from(line.matchAll(PATTERN), (m): Token => {
    const text = m[0]
    if (m[1]) return { text, kind: 'comment' }
    if (m[2]) return { text, kind: 'string' }
    if (m[3]) { head = false; return { text, kind: 'directive' } }
    if (m[4]) return { text, kind: 'account' }
    if (m[5]) return { text, kind: 'number' }
    if (!m[6]) return { text, kind: 'plain' }
    if (/^\s*:/.test(line.slice(m.index + text.length))) return { text, kind: 'label' }
    if (!head) return { text, kind: 'name' }
    head = false
    return { text, kind: /^(VERIFY_\w+|HASH|TXHASH)$/i.test(text) ? 'crypto' : 'op' }
  })
}
