import { useEffect, useRef, useState } from 'react'
import { type Check, type Engine, SCHEME_NAMES } from '../engine'
import { count, download, short } from '../format'
import type { PlaygroundState } from './usePlayground'

type Tab = 'trace' | 'receipt' | 'bytecode' | 'problems'

function Trace({ p }: { p: PlaygroundState }) {
  const end = useRef<HTMLDivElement>(null)
  const { trace, status, message, line, events } = p.view
  useEffect(() => { end.current?.scrollTo({ top: end.current.scrollHeight }) }, [trace.length, status, p.view.steps])
  const who = new Map(p.view.accounts.map((a) => [a.address, a.name]))
  return (
    <div className="log" ref={end} role="log" aria-label="Instruction trace" tabIndex={0}>
      {status === 'idle' && <p className="hint">Run or step the contract to see each instruction here.</p>}
      {trace.length > 0 && trace[0].step > 1 && <p className="hint">Showing the last {trace.length} of {count(p.view.steps)} instructions.</p>}
      {trace.map((t) => (
        <div key={t.step} className="entry"><span>{t.step}</span><span>line {t.line}</span><code>{t.text.replace(/0x[0-9a-f]{64}/, (h) => who.get(h) ? `@${who.get(h)}` : short(h))}</code><span>{count(t.fuel)}</span><em>{t.note}</em></div>
      ))}
      {status === 'committed' && <p className="verdict committed">Committed. {events.length > 0 && `${events.length} event${events.length > 1 ? 's' : ''}: ${events.map((e) => `[${e.map((w) => (who.has(w) ? `@${who.get(w)}` : short(w))).join(', ')}]`).join(' ')}`}</p>}
      {status === 'reverted' && <p className="verdict failed">Reverted at line {line}: {message}. Nothing was committed.</p>}
      {status === 'rejected' && <p className="verdict failed">Rejected before the first instruction: {message}. Nothing was committed.</p>}
    </div>
  )
}

function ReceiptView({ p, engine }: { p: PlaygroundState; engine: Engine }) {
  const { receipt: r, receiptText } = p
  const [checked, setChecked] = useState<{ name: string; checks?: Check[]; error?: string }>()
  const check = (name: string, text: string) => {
    try { setChecked({ name, checks: engine.replay(text) }) } catch (e) { setChecked({ name, error: e instanceof Error ? e.message : String(e) }) }
  }
  useEffect(() => setChecked(undefined), [receiptText])
  const unchanged = r && r.stateRootBefore === r.stateRootAfter
  return (
    <div className="log receipt">
      <div className="actions">
        <button className="button small" disabled={!receiptText} onClick={() => r && receiptText && download(`qvm-receipt-${r.id.slice(2, 10)}.json`, receiptText)}>Download receipt</button>
        <button className="button small quiet" disabled={!receiptText} onClick={() => receiptText && check('This receipt', receiptText)}>Replay it</button>
        <label className="button small quiet">Check a file
          <input type="file" accept=".json,application/json" className="sr-only" onChange={async (e) => {
            const file = e.target.files?.[0]
            e.target.value = ''
            if (file) check(file.name, file.size > 8_000_000 ? '' : await file.text())
          }} />
        </label>
      </div>
      {checked && (
        <div className="checks" role="status">
          {checked.error ? <p className="verdict failed">{checked.name}: {checked.error}</p> : <>
            <p className={checked.checks?.every((c) => c.ok) ? 'verdict committed' : 'verdict failed'}>{checked.name} {checked.checks?.every((c) => c.ok) ? 'matches a fresh run.' : 'does not match a fresh run.'}</p>
            <ul>{checked.checks?.map((c) => <li key={c.name} className={c.ok ? undefined : 'bad'}>{c.ok ? 'Yes' : 'No'} <span>{c.name}</span></li>)}</ul>
          </>}
        </div>
      )}
      {!r ? <p className="hint">A receipt appears when a transaction ends, whether or not it succeeds.</p> : (
        <dl className="facts">
          <dt>Outcome</dt><dd>{r.outcome.status}{'message' in r.outcome && `: ${r.outcome.message}`}</dd>
          <dt>Fuel and steps</dt><dd>{count(r.fuelUsed)} fuel, {count(r.steps)} instructions</dd>
          <dt>Signed size</dt><dd>{count(r.transactionBytes)} bytes, sender uses {SCHEME_NAMES[r.signedTransaction.transaction.scheme]}{r.signedTransaction.witnesses.length > 0 && `, ${r.signedTransaction.witnesses.length} witness${r.signedTransaction.witnesses.length > 1 ? 'es' : ''}`}</dd>
          <dt>Transaction digest</dt><dd><code>{r.transactionDigest}</code></dd>
          <dt>State root before</dt><dd><code>{r.stateRootBefore}</code></dd>
          <dt>State root after</dt><dd><code>{r.stateRootAfter}</code>{unchanged && ' (unchanged)'}</dd>
          <dt>Receipt id</dt><dd><code>{r.id}</code></dd>
        </dl>
      )}
    </div>
  )
}

export function Output({ p, engine }: { p: PlaygroundState; engine: Engine }) {
  const [tab, setTab] = useState<Tab>('trace')
  const problems = p.errors.length + (p.problem ? 1 : 0)
  useEffect(() => { if (p.problem) setTab('problems') }, [p.problem])
  useEffect(() => { if (p.view.status === 'running') setTab((t) => (t === 'problems' ? 'trace' : t)) }, [p.view.status])
  const tabs: [Tab, string][] = [['trace', 'Trace'], ['receipt', 'Receipt'], ['bytecode', 'Bytecode'], ['problems', problems ? `Problems (${problems})` : 'Problems']]
  return (
    <>
      <div className="tabs" role="tablist" aria-label="Output">
        {tabs.map(([id, label]) => <button key={id} role="tab" aria-selected={tab === id} onClick={() => setTab(id)}>{label}</button>)}
      </div>
      {tab === 'trace' && <Trace p={p} />}
      {tab === 'receipt' && <ReceiptView p={p} engine={engine} />}
      {tab === 'bytecode' && (
        <div className="log">
          {p.dirty && <p className="hint">This is the last version that was deployed. Run again to update it.</p>}
          {p.deployed && <>
            <p className="hex">{p.deployed.bytecode}</p>
            {p.deployed.disassembly.map((d) => <div key={d.pc} className={d.pc === p.view.pc && p.view.status === 'running' ? 'entry listing now' : 'entry listing'}><span>{d.pc}</span><span>line {d.line}</span><code>{d.text}</code></div>)}
          </>}
        </div>
      )}
      {tab === 'problems' && (
        <div className="log">
          {p.problem && <p className="verdict failed">{p.problem}</p>}
          {p.errors.map((e) => <p key={`${e.line}:${e.column}`} className="verdict failed">Line {e.line}, column {e.column}: {e.message}</p>)}
          {!problems && <p className="hint">None</p>}
        </div>
      )}
    </>
  )
}
