import { type CSSProperties, type KeyboardEvent as Key, type PointerEvent, useEffect, useState } from 'react'
import { Link, useParams } from 'wouter'
import { Header, usePage } from '../components/Site'
import type { Engine } from '../engine'
import { useEngine } from '../engine/useEngine'
import { EXAMPLES } from '../examples'
import { Editor } from './Editor'
import { Guided } from './Guided'
import { Lab } from './Lab'
import { MachinePanel } from './Machine'
import { Output } from './Output'
import { TransactionPanel } from './Transaction'
import { SPEEDS, usePlayground } from './usePlayground'

const STATUS = { idle: 'Ready', running: 'Paused', committed: 'Committed', reverted: 'Reverted', rejected: 'Rejected' }
const PANES = [['code', 'Code'], ['tx', 'Transaction'], ['machine', 'Machine'], ['output', 'Output']] as const
type Pane = (typeof PANES)[number][0]

/** A divider that can be dragged, or moved with the arrow keys. */
function Splitter({ label, value, min, max, axis, sign, onChange }: { label: string; value: number; min: number; max: number; axis: 'x' | 'y'; sign: 1 | -1; onChange: (v: number) => void }) {
  const clamp = (v: number) => Math.min(max, Math.max(min, v))
  const drag = (e: PointerEvent<HTMLDivElement>) => {
    const from = axis === 'x' ? e.clientX : e.clientY
    const target = e.currentTarget
    target.setPointerCapture(e.pointerId)
    const move = (m: globalThis.PointerEvent) => onChange(clamp(value + sign * ((axis === 'x' ? m.clientX : m.clientY) - from)))
    const end = () => { target.removeEventListener('pointermove', move); target.removeEventListener('pointerup', end); target.removeEventListener('pointercancel', end) }
    target.addEventListener('pointermove', move)
    target.addEventListener('pointerup', end)
    target.addEventListener('pointercancel', end)
  }
  const keys = (e: Key) => {
    const by = (axis === 'x' ? { ArrowLeft: -16, ArrowRight: 16 } : { ArrowUp: -16, ArrowDown: 16 })[e.key as never] as number | undefined
    if (by) { e.preventDefault(); onChange(clamp(value + sign * by)) }
  }
  return <div className={`splitter ${axis}`} role="separator" aria-label={label} aria-orientation={axis === 'x' ? 'vertical' : 'horizontal'} aria-valuenow={value} aria-valuemin={min} aria-valuemax={max} tabIndex={0} onPointerDown={drag} onKeyDown={keys} />
}

function Workbench({ engine }: { engine: Engine }) {
  const p = usePlayground(engine)
  const [pane, setPane] = useState<Pane>('code')
  const [document, setDocument] = useState(0)
  const [left, setLeft] = useState(336)
  const [right, setRight] = useState(336)
  const [bottom, setBottom] = useState(250)
  const example = EXAMPLES.find((e) => e.id === p.draft.example)
  const edited = !!example && (example.source !== p.draft.source || JSON.stringify(example.scenario) !== JSON.stringify(p.draft.scenario))
  const running = p.view.status === 'running'
  const blocked = p.errors.length > 0 && !running
  const open = (id: string) => {
    const next = EXAMPLES.find((e) => e.id === id)
    if (!next) return
    p.load(next)
    setDocument((d) => d + 1)
  }

  useEffect(() => {
    const keys = (e: KeyboardEvent) => {
      const act = (e.ctrlKey || e.metaKey) && e.key === 'Enter' ? (p.playing ? p.pause : blocked ? undefined : p.run)
        : e.key === 'F10' ? (blocked ? undefined : p.step)
        : e.key === 'Escape' && e.shiftKey ? p.stop : null
      if (act === null) return
      e.preventDefault()
      act?.()
    }
    addEventListener('keydown', keys)
    return () => removeEventListener('keydown', keys)
  })

  return (
    <main className="workbench" data-pane={pane} style={{ '--left': `${left}px`, '--right': `${right}px`, '--bottom': `${bottom}px` } as CSSProperties}>
      <h1 className="sr-only">Contract playground</h1>
      <div className="toolbar">
        <label><span className="sr-only">Example</span>
          <select value={p.draft.example} onChange={(e) => open(e.target.value)}>{EXAMPLES.map((e) => <option key={e.id} value={e.id}>{e.title}</option>)}</select>
        </label>
        {edited && <button className="text" onClick={() => { if (confirm('Replace your edits with the original example?')) open(p.draft.example) }}>Restore example</button>}
        <div className="controls">
          {p.playing
            ? <button className="button small" onClick={p.pause}>Pause</button>
            : <button className="button small" onClick={p.run} disabled={blocked} title="Ctrl or Cmd + Enter">{running ? 'Continue' : 'Run'}</button>}
          <button className="button small quiet" onClick={p.step} disabled={p.playing || blocked} title="F10">Step</button>
          <button className="button small quiet" onClick={p.stop} disabled={p.view.status === 'idle'} title="Shift + Escape">Reset</button>
          <label className="speed"><span className="sr-only">Speed</span>
            <select value={p.speed} onChange={(e) => p.setSpeed(Number(e.target.value))}>{SPEEDS.map(([label, value]) => <option key={label} value={value}>{label}</option>)}</select>
          </label>
        </div>
        <p className={`status ${p.view.status}`} role="status">
          {blocked ? 'Fix the problems to run' : p.playing ? 'Running' : STATUS[p.view.status]}
        </p>
      </div>
      <div className="tabs pane-tabs" role="tablist" aria-label="Panels">
        {PANES.map(([id, label]) => <button key={id} role="tab" aria-selected={pane === id} data-tab={id} onClick={() => setPane(id)}>{label}</button>)}
      </div>
      <aside className="pane pane-tx" aria-label="Transaction and accounts"><TransactionPanel p={p} /></aside>
      <Splitter label="Resize the transaction panel" axis="x" sign={1} value={left} min={260} max={480} onChange={setLeft} />
      <div className="pane pane-code">
        <Editor key={document} engine={engine} document={`${document}`} source={p.draft.source} names={p.names} line={p.view.line} status={p.view.status} onChange={p.setSource} onBreakpoints={p.setBreakpoints} />
      </div>
      <Splitter label="Resize the output panel" axis="y" sign={-1} value={bottom} min={120} max={520} onChange={setBottom} />
      <div className="pane pane-output"><Output p={p} engine={engine} /></div>
      <Splitter label="Resize the machine panel" axis="x" sign={-1} value={right} min={280} max={520} onChange={setRight} />
      <aside className="pane pane-machine" aria-label="Machine state"><MachinePanel p={p} /></aside>
    </main>
  )
}

/** Address, page title and label. The first is for people who have never seen a contract. */
const TABS = [['guided', 'Guided run', 'Guided'], [undefined, 'Playground', 'Advanced'], ['lab', 'Cryptography lab', 'Lab']] as const

export default function Playground() {
  const { tab } = useParams()
  const [, title] = TABS.find(([id]) => id === tab) ?? TABS[1]
  usePage(title)
  const { engine, failed } = useEngine()
  return (
    <div className={title === 'Playground' ? 'app fixed' : 'app'}>
      <Header>
        <div className="segments app-switch" role="group" aria-label="Playground section">
          {TABS.map(([id, name, label]) => <Link key={label} href={id ? `/playground/${id}` : '/playground'} aria-current={name === title ? 'page' : undefined}>{label}</Link>)}
        </div>
      </Header>
      {!engine ? <main className="loading" role="status">{failed ? 'The engine did not load. This browser may not support WebAssembly, or the connection dropped. Reload to try again.' : 'Loading the engine'}</main>
        : tab === 'lab' ? <Lab engine={engine} /> : tab === 'guided' ? <Guided engine={engine} /> : <Workbench engine={engine} />}
    </div>
  )
}
