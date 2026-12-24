import { autocompletion, completionKeymap } from '@codemirror/autocomplete'
import { defaultKeymap, history, historyKeymap, indentWithTab } from '@codemirror/commands'
import { HighlightStyle, StreamLanguage, syntaxHighlighting } from '@codemirror/language'
import { lintGutter, linter } from '@codemirror/lint'
import { highlightSelectionMatches, search, searchKeymap } from '@codemirror/search'
import { type Range, RangeSet, StateEffect, StateField } from '@codemirror/state'
import { Decoration, EditorView, GutterMarker, drawSelection, gutter, highlightActiveLine, keymap, lineNumbers } from '@codemirror/view'
import { Tag } from '@lezer/highlight'
import { useEffect, useRef } from 'react'
import type { Engine, Spec } from '../engine'
import { type Kind, type Token, tokenize } from '../lang'

const KINDS: Kind[] = ['comment', 'string', 'directive', 'account', 'number', 'label', 'crypto', 'op', 'name']
const tags = Object.fromEntries(KINDS.map((k) => [k, Tag.define()]))

const language = StreamLanguage.define<{ tokens: Token[] }>({
  startState: () => ({ tokens: [] }),
  token(stream, state) {
    if (stream.sol()) state.tokens = tokenize(stream.string)
    const token = state.tokens.shift()
    if (!token) { stream.skipToEnd(); return null }
    stream.pos += token.text.length
    return token.kind === 'plain' ? null : token.kind
  },
  copyState: (s) => ({ tokens: [...s.tokens] }),
  languageData: { commentTokens: { line: ';' } },
  tokenTable: tags,
})
const colours = HighlightStyle.define(KINDS.map((k) => ({ tag: tags[k], class: `t-${k}` })))

const theme = EditorView.theme({
  '&': { height: '100%', color: 'var(--code-ink)', backgroundColor: 'var(--code)' },
  '.cm-scroller': { fontFamily: 'var(--mono)', fontSize: '13px', lineHeight: '1.65' },
  '.cm-content': { padding: '12px 0', caretColor: '#fff' },
  '.cm-line': { padding: '0 16px 0 6px' },
  '.cm-gutters': { backgroundColor: 'var(--code)', color: 'var(--code-quiet)', border: 'none' },
  '.cm-lineNumbers .cm-gutterElement': { padding: '0 8px 0 4px', minWidth: '30px' },
  '.cm-activeLine': { backgroundColor: '#ffffff08' },
  '.cm-cursor': { borderLeftColor: '#fff' },
  '&.cm-focused .cm-selectionBackground, .cm-selectionBackground': { backgroundColor: '#ffffff2b !important' },
  '.cm-tooltip': { backgroundColor: '#26251f', color: 'var(--code-ink)', border: '1px solid #45433b' },
  '.cm-tooltip-autocomplete ul li[aria-selected]': { backgroundColor: '#ffffff24', color: '#fff' },
  '.cm-panels': { backgroundColor: '#201f1b', color: 'var(--code-ink)' },
  '.cm-textfield, .cm-button': { backgroundColor: '#2c2b25', backgroundImage: 'none', color: 'inherit', borderColor: '#45433b' },
}, { dark: true })

const setLine = StateEffect.define<{ line: number | null; status: string }>()
const currentLine = StateField.define({
  create: () => Decoration.none,
  update(value, tr) {
    for (const effect of tr.effects) {
      if (!effect.is(setLine)) continue
      const { line, status } = effect.value
      if (!line || line > tr.state.doc.lines) return Decoration.none
      return Decoration.set([Decoration.line({ class: `cm-now cm-now-${status}` }).range(tr.state.doc.line(line).from)])
    }
    return value.map(tr.changes)
  },
  provide: (f) => EditorView.decorations.from(f),
})

const dot = new (class extends GutterMarker {
  toDOM() { return Object.assign(document.createElement('i'), { className: 'cm-dot' }) }
})()
const toggle = StateEffect.define<number>()
const breakpointField = StateField.define<RangeSet<GutterMarker>>({
  create: () => RangeSet.empty,
  update(marks, tr) {
    let next = marks.map(tr.changes)
    for (const effect of tr.effects) {
      if (!effect.is(toggle)) continue
      let found = false
      next.between(effect.value, effect.value, () => { found = true })
      const add: Range<GutterMarker>[] = found ? [] : [dot.range(effect.value)]
      next = next.update({ add, filter: (from) => from !== effect.value })
    }
    return next
  },
})
const breakpointGutter = [
  breakpointField,
  gutter({
    class: 'cm-breakpoints',
    markers: (view) => view.state.field(breakpointField),
    initialSpacer: () => dot,
    domEventHandlers: {
      mousedown(view, block) { view.dispatch({ effects: toggle.of(block.from) }); return true },
    },
  }),
]

interface Props {
  engine: Engine
  source: string
  /** Changes when a different document is loaded, which clears history and breakpoints. */
  document: string
  names: string[]
  line: number | null
  status: string
  onChange: (source: string) => void
  onBreakpoints: (lines: number[]) => void
}

export function Editor({ engine, source, document: id, names, line, status, onChange, onBreakpoints }: Props) {
  const host = useRef<HTMLDivElement>(null)
  const view = useRef<EditorView>(null)
  const props = useRef({ source, names, onChange, onBreakpoints })
  props.current = { source, names, onChange, onBreakpoints }

  useEffect(() => {
    const words = engine.describe().instructions.map((s: Spec) => ({ label: s.name, type: 'keyword', detail: s.before || s.after ? `${s.before || '–'} → ${s.after || '–'}` : '', info: s.summary }))
    const editor = new EditorView({
      parent: host.current!,
      doc: props.current.source,
      extensions: [
        breakpointGutter, lintGutter(), lineNumbers(), history(), drawSelection(), highlightActiveLine(), highlightSelectionMatches(), search({ top: true }),
        language, syntaxHighlighting(colours), theme, currentLine,
        EditorView.contentAttributes.of({ 'aria-label': 'Contract source' }),
        autocompletion({
          override: [(context) => {
            const word = context.matchBefore(/[@.\w]+/)
            if (!word && !context.explicit) return null
            const before = context.state.doc.lineAt(context.pos).text.slice(0, (word?.from ?? context.pos) - context.state.doc.lineAt(context.pos).from)
            if (!before.trim()) return { from: word?.from ?? context.pos, options: [...words, { label: '.slot', type: 'keyword' }, { label: '.const', type: 'keyword' }] }
            const text = context.state.doc.toString()
            const defined = [...text.matchAll(/^\s*\.(?:slot|const)\s+(\w+)/gm), ...text.matchAll(/^\s*(\w+)\s*:/gm)].map((m) => ({ label: m[1], type: 'variable' }))
            return { from: word?.from ?? context.pos, options: [...defined, ...props.current.names.map((n) => ({ label: `@${n}`, type: 'constant' }))] }
          }],
        }),
        linter((v) => {
          const { doc } = v.state
          const result = engine.check(doc.toString(), props.current.names)
          return result.ok ? [] : result.errors.map((e) => {
            const at = doc.line(Math.min(doc.lines, Math.max(1, e.line)))
            const from = Math.min(at.to, at.from + Math.max(0, e.column - 1))
            return { from, to: Math.min(at.to, from + e.length), severity: 'error' as const, message: e.message }
          })
        }, { delay: 250 }),
        keymap.of([...completionKeymap, ...searchKeymap, ...historyKeymap, ...defaultKeymap.filter((k) => k.key !== 'Mod-Enter'), indentWithTab]),
        EditorView.updateListener.of((update) => {
          if (update.docChanged) props.current.onChange(update.state.doc.toString())
          if (update.docChanged || update.transactions.some((t) => t.effects.some((e) => e.is(toggle)))) {
            const lines: number[] = []
            update.state.field(breakpointField).between(0, update.state.doc.length, (from) => { lines.push(update.state.doc.lineAt(from).number) })
            props.current.onBreakpoints(lines)
          }
        }),
      ],
    })
    view.current = editor
    return () => editor.destroy()
  }, [engine, id])

  useEffect(() => {
    const editor = view.current
    if (!editor) return
    const at = line && line <= editor.state.doc.lines ? editor.state.doc.line(line).from : null
    editor.dispatch({ effects: [setLine.of({ line, status }), ...(at === null ? [] : [EditorView.scrollIntoView(at, { y: 'nearest', yMargin: 40 })])] })
  }, [line, status, id])

  return <div className="editor" ref={host} />
}
