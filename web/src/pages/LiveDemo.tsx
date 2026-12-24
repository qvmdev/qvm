import { useEffect, useRef, useState } from 'react'
import { Link } from 'wouter'
import { Code } from '../components/Code'
import type { Engine, Tamper, View } from '../engine'
import { useEngine } from '../engine/useEngine'
import { EXAMPLES } from '../examples'
import { count, short } from '../format'

const vault = EXAMPLES[0]
const CASES: { id: Tamper; label: string }[] = [
  { id: 'none', label: 'Signed properly' },
  { id: 'witness', label: 'Owner’s signature damaged' },
  { id: 'argument', label: 'Amount changed after signing' },
]

function Run({ engine }: { engine: Engine }) {
  const [session] = useState(() => {
    const s = engine.session()
    s.deploy(vault.source, vault.scenario)
    return s
  })
  const [tamper, setTamper] = useState<Tamper>('none')
  const [round, setRound] = useState(0)
  const [view, setView] = useState<View>(session.view)
  const [root, setRoot] = useState('')
  const code = useRef<HTMLDivElement>(null)

  useEffect(() => {
    session.reset()
    setRoot(session.view().stateRoot)
    session.begin(vault.scenario.transaction, tamper)
    if (matchMedia('(prefers-reduced-motion: reduce)').matches) session.step(1000)
    setView(session.view())
    const timer = setInterval(() => {
      session.step(1)
      const next = session.view()
      setView(next)
      if (next.status !== 'running') clearInterval(timer)
    }, 260)
    return () => clearInterval(timer)
  }, [session, tamper, round])

  // Keep the current line in sight without moving the page.
  useEffect(() => {
    const box = code.current
    const line = box?.querySelector<HTMLElement>('.now')
    if (box && line) box.scrollTo({ top: line.offsetTop - box.clientHeight / 2, behavior: 'smooth' })
  }, [view.line])

  const names = new Map(view.accounts.map((a) => [a.address, `@${a.name}`]))
  const cell = (id: string) => view.accounts.find((a) => a.name === id)!
  const done = view.status !== 'running' && view.status !== 'idle'
  const failed = view.status === 'reverted' || view.status === 'rejected'
  return (
    <>
      <div className="demo-bar">
        <div className="segments dark" role="group" aria-label="Choose a transaction">
          {CASES.map((c) => <button key={c.id} aria-pressed={tamper === c.id} onClick={() => { setTamper(c.id); setRound(round + 1) }}>{c.label}</button>)}
        </div>
        <Link href="/playground?example=vault" className="demo-open">Open in playground</Link>
      </div>
      <div className="demo-main">
        <div className="demo-code" ref={code}><Code source={vault.source} current={view.line} numbers /></div>
        <div className="demo-side">
          <div>
            <h3>Stack</h3>
            <ol className="stack">{view.stack.length ? [...view.stack].reverse().map((v, i) => <li key={view.stack.length - i}>{names.get(v) ?? short(v)}</li>) : <li className="hint">Empty</li>}</ol>
          </div>
          <dl>
            <dt>Vault holds</dt><dd key={`v${cell('contract').pending}`} className="tick">{count(Number(cell('contract').pending))}</dd>
            <dt>Bob holds</dt><dd key={`b${cell('bob').pending}`} className="tick">{count(Number(cell('bob').pending))}</dd>
            <dt>Fuel used</dt><dd>{count(view.fuelUsed)}</dd>
            <dt>State root before</dt><dd>{short(root, 10, 4)}</dd>
            <dt>State root now</dt><dd>{short(view.stateRoot, 10, 4)}</dd>
          </dl>
          <p className={`demo-result ${done ? (failed ? 'failed' : 'committed') : ''}`} role="status">
            {!done ? 'Running' : failed ? `${view.status === 'rejected' ? 'Rejected' : 'Reverted'}. Nothing changed.` : 'Committed. Bob was paid.'}
          </p>
        </div>
      </div>
    </>
  )
}

/** The vault example, run by the real engine as the visitor watches. */
export function LiveDemo() {
  const { engine, failed } = useEngine()
  return (
    <div className="demo" aria-label="A contract running in your browser">
      {engine ? <Run engine={engine} /> : (
        <>
          <div className="demo-bar"><span className="hint">{failed ? 'This browser could not load the engine.' : 'Loading the engine'}</span></div>
          <div className="demo-main"><div className="demo-code"><Code source={vault.source} numbers /></div><div className="demo-side" /></div>
        </>
      )}
    </div>
  )
}
