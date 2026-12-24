import { type ReactNode, useEffect, useMemo, useRef, useState } from 'react'
import { Link } from 'wouter'
import { type Engine, type Receipt, type Tamper, type TransactionRequest, type View, fromHex, toHex } from '../engine'
import { EXAMPLES } from '../examples'
import { count } from '../format'
import { Bytes } from './Bytes'

const { source, scenario } = EXAMPLES.find((e) => e.id === 'approval')!
const PEOPLE = { contract: 'The vault', bob: 'Bob', mallory: 'Mallory' } as const
type Person = keyof typeof PEOPLE
type Payee = 'bob' | 'mallory'
interface Terms { amount: string; to: Payee }
interface Approval extends Terms { payment: string; signature: Uint8Array }

const CHANGES = [
  ['none', 'Nothing. Send it as she signed it'],
  ['amount', 'The amount'],
  ['to', 'Who gets paid'],
  ['approval', 'Alice’s signature'],
  ['delivery', 'Bob’s signature'],
] as const
type Change = (typeof CHANGES)[number][0]

type Mark = 'wait' | 'now' | 'passed' | 'failed' | 'skipped'
interface Run {
  marks: [Mark, Mark, Mark, Mark]
  /** Balances on the working copy, while there is one to show. */
  copy?: Record<Person, number>
  sent: Terms
  /** Why it was refused, in plain words. */
  why?: string
}

const balances = (view: View, key: 'committed' | 'pending') =>
  Object.fromEntries(Object.keys(PEOPLE).map((p) => [p, Number(view.accounts.find((a) => a.name === p)![key])])) as Record<Person, number>
const usable = (amount: string) => /^[1-9]\d{0,5}$/.test(amount)
const say = ({ amount, to }: Terms) => `${count(Number(amount))} to ${PEOPLE[to]}`
const pause = (ms: number) => new Promise((done) => setTimeout(done, matchMedia('(prefers-reduced-motion: reduce)').matches ? 0 : ms))

/** A balance as a number and as a length, out of everything there is. */
const Balance = ({ value, total, changed }: { value: number; total: number; changed?: boolean }) => (
  <div className={changed ? 'balance changed' : 'balance'}><b>{count(value)}</b><i style={{ width: `${(value / total) * 100}%` }} /></div>
)

const Step = ({ n, title, off, children }: { n: number; title: string; off?: boolean; children: ReactNode }) => (
  <section className={off ? 'guide-step off' : 'guide-step'} aria-label={title}><h2><span>{n}</span>{title}</h2>{children}</section>
)

/** One payment from a vault, for people who have never read a contract. Every result comes from the engine. */
export function Guided({ engine }: { engine: Engine }) {
  const [session] = useState(() => {
    const s = engine.session()
    s.deploy(source, scenario)
    return s
  })
  const [view, setView] = useState<View>(session.view)
  const [terms, setTerms] = useState<Terms>({ amount: '250', to: 'bob' })
  const [approval, setApproval] = useState<Approval>()
  const [signature, setSignature] = useState<Uint8Array>()
  const [change, setChange] = useState<Change>('none')
  const [other, setOther] = useState('900')
  const [run, setRun] = useState<Run>()
  const [busy, setBusy] = useState(false)
  const alive = useRef(true)
  const machine = useRef<HTMLDivElement>(null)
  useEffect(() => { alive.current = true; return () => { alive.current = false } }, [])

  // While a transaction runs, what is real is what was committed before it.
  const now = view.status === 'running' ? 'committed' : 'pending'
  const real = balances(view, now)
  const total = useMemo(() => Object.values(balances(session.view(), 'pending')).reduce((a, b) => a + b), [session])
  const payment = String(Number(view.state.find((c) => c.name === 'payments')![now]))

  const request = ({ amount, to }: Terms, signed: Terms & { payment: string }, made?: Uint8Array): TransactionRequest => ({
    ...scenario.transaction,
    args: [amount, `@${to}`],
    witnesses: [{ by: 'alice', over: ['@contract', signed.amount, `@${signed.to}`, signed.payment], signature: made && toHex(made) }],
  })

  const sign = () => {
    // With no fuel this is refused before it starts, which leaves us holding what Alice signed.
    session.begin({ ...request(terms, { ...terms, payment }), fuelLimit: 0 }, 'none')
    const receipt = JSON.parse(session.receipt()!) as Receipt
    session.clear()
    const made = fromHex(receipt.signedTransaction.witnesses[0].signature)
    setApproval({ ...terms, payment, signature: made })
    setSignature(made)
    setChange('none')
    setRun(undefined)
    setView(session.view())
  }

  const restart = () => {
    session.reset()
    setView(session.view())
    setApproval(undefined)
    setSignature(undefined)
    setChange('none')
    setRun(undefined)
  }

  const choose = (next: Change) => {
    if (!approval) return
    setChange(next)
    const damaged = approval.signature.slice()
    if (next === 'approval') damaged[0] ^= 1
    setSignature(damaged)
  }
  const flip = (i: number) => {
    if (!approval || !signature || busy) return
    const next = signature.slice()
    next[i] ^= 1
    setSignature(next)
    setChange(next.some((b, at) => b !== approval.signature[at]) ? 'approval' : 'none')
  }

  const sent: Terms | undefined = approval && {
    amount: change === 'amount' ? other : approval.amount,
    to: change === 'to' ? (approval.to === 'bob' ? 'mallory' : 'bob') : approval.to,
  }

  const send = async () => {
    if (!approval || !signature || !sent) return
    setBusy(true)
    if (machine.current && machine.current.getBoundingClientRect().top > innerHeight * 0.5) machine.current.scrollIntoView({ block: 'start' })
    const tamper: Tamper = change === 'delivery' ? 'signature' : 'none'
    session.begin(request(sent, approval, signature), tamper)

    const show = (marks: Run['marks'], more: Partial<Run> = {}) => {
      if (!alive.current) return
      setRun({ marks, sent, ...more })
      setView(session.view())
    }
    /** Runs until this instruction is done, or the transaction is over. */
    const through = (name: string) => {
      let at = session.view()
      while (at.status === 'running') {
        session.step(1)
        at = session.view()
        if (at.trace.at(-1)?.text === name) break
      }
      return at
    }

    let at = session.view()
    show(['now', 'wait', 'wait', 'wait'])
    await pause(900)
    if (at.status === 'rejected') {
      show(['failed', 'skipped', 'skipped', 'skipped'], { why: 'Bob’s signature does not match the transaction that arrived, so the contract was never started.' })
      return setBusy(false)
    }

    const before = balances(at, 'pending')
    show(['passed', 'now', 'wait', 'wait'], { copy: before })
    await pause(700)
    at = through('TRANSFER')
    if (at.status !== 'running') {
      show(['passed', 'failed', 'skipped', 'failed'], { copy: before, why: `The vault holds ${count(before.contract)}, which is not enough to pay ${count(Number(sent.amount))}.` })
      return setBusy(false)
    }
    const copy = balances(at, 'pending')
    show(['passed', 'passed', 'now', 'wait'], { copy })
    await pause(1500)
    at = through('REQUIRE')
    if (at.status !== 'running') {
      show(['passed', 'passed', 'failed', 'now'], { copy })
      await pause(1100)
      const damaged = signature.filter((b, i) => b !== approval.signature[i]).length
      const why = [
        say(sent) !== say(approval) && `Alice signed ${say(approval)}. What arrived says ${say(sent)}.`,
        damaged > 0 && `${count(damaged)} ${damaged === 1 ? 'byte' : 'bytes'} of Alice’s signature changed after she signed.`,
        approval.payment !== payment && 'This approval was already used. Alice has to sign again for another payment.',
      ].filter(Boolean).join(' ')
      show(['passed', 'passed', 'failed', 'failed'], { copy, why })
      return setBusy(false)
    }
    show(['passed', 'passed', 'passed', 'now'], { copy })
    await pause(1000)
    through('HALT')
    show(['passed', 'passed', 'passed', 'passed'], { copy })
    setBusy(false)
  }

  const over = !!run && !busy
  const outcome = over ? view.status : busy ? 'running' : 'idle'
  const headline = !run ? (approval ? 'Ready to send' : 'Waiting for Alice')
    : outcome === 'committed' ? `Accepted. ${say(run.sent)}.`
    : outcome === 'reverted' ? 'Refused, and undone'
    : outcome === 'rejected' ? 'Refused at the door'
    : ['Checking who sent it', 'Paying, on a copy', 'Checking what Alice signed', run.marks[2] === 'failed' ? 'Throwing the copy away' : 'Making it real'][run.marks.indexOf('now')]
  const detail = !run ? (approval ? 'Nothing moves until you send it.' : 'The vault pays nobody without her signature.')
    : outcome === 'committed' ? 'The copy became the real state.'
    : outcome === 'reverted' || outcome === 'rejected' ? `${run.why} No balance changed.`
    : 'The real balances stay as they are until every check has passed.'
  const ready = !!sent && usable(sent.amount) && !busy

  return (
    <main className="guide">
      <header>
        <h1>Try to cheat the vault</h1>
        <p>A vault holds {count(Number(scenario.contractBalance))} and belongs to Alice. It pays out only if she signed for that exact amount and person. Get her to sign, change something behind her back, and see if you can get away with it.</p>
      </header>
      <div className="guide-steps">
        <Step n={1} title="Alice signs an approval">
          {!approval ? <>
            <div className="sentence">
              <label>Pay <input value={terms.amount} inputMode="numeric" maxLength={6} aria-label="Amount to approve" onChange={(e) => setTerms({ ...terms, amount: e.target.value })} /></label>
              <label>to <select value={terms.to} aria-label="Who to approve" onChange={(e) => setTerms({ ...terms, to: e.target.value as Payee })}><option value="bob">Bob</option><option value="mallory">Mallory</option></select></label>
            </div>
            <button className="button" onClick={sign} disabled={!usable(terms.amount)}>Sign as Alice</button>
            {!usable(terms.amount) && <p className="hint" role="alert">Use a whole number from 1 to 999,999.</p>}
          </> : <>
            <div className="row-head"><p className="signed">Alice signed <b>{say(approval)}</b></p><button className="text" onClick={sign} disabled={busy}>Sign again</button></div>
            <div className="signature" key={toHex(approval.signature.slice(0, 8))}><Bytes data={signature!} original={approval.signature} onFlip={flip} label="Alice’s signature" cell={matchMedia('(max-width: 480px)').matches ? 5 : 6} /></div>
            <p className="hint">Her real ML-DSA-44 signature, {count(approval.signature.length)} bytes. One square is one byte. Pick any of them to damage it.</p>
          </>}
        </Step>

        <Step n={2} title="Change something behind her back" off={!approval}>
          <fieldset disabled={!approval || busy}>
            <legend className="sr-only">What to change</legend>
            {CHANGES.map(([id, label]) => (
              <div className="choice" key={id}>
                <label><input type="radio" name="change" checked={change === id} onChange={() => choose(id)} />{label}</label>
                {change === id && id === 'amount' && <span>to <input value={other} inputMode="numeric" maxLength={6} aria-label="New amount" onChange={(e) => setOther(e.target.value)} /></span>}
                {change === id && id === 'to' && <span>to <b>{PEOPLE[sent!.to]}</b></span>}
                {change === id && id === 'approval' && <span>one or more bytes, in red above</span>}
                {change === id && id === 'delivery' && <span>one bit, on the transaction he sends</span>}
              </div>
            ))}
          </fieldset>
        </Step>

        <Step n={3} title="Bob sends it to the machine" off={!approval}>
          <p className="sending">{sent ? <>The transaction says <b className={say(sent) === say(approval!) ? undefined : 'altered'}>{usable(sent.amount) ? say(sent) : 'nothing usable yet'}</b></> : 'There is nothing to send yet.'}</p>
          <div className="actions">
            <button className="button" onClick={send} disabled={!ready}>{busy ? 'Running' : over ? 'Send again' : 'Send it'}</button>
            {(approval || run) && <button className="text" onClick={restart} disabled={busy}>Start over</button>}
          </div>
        </Step>
      </div>

      <div className="guide-machine" ref={machine} data-outcome={outcome}>
        <div className="verdict-line" role="status"><p>{headline}</p><p>{detail}</p></div>
        <table className="ledger">
          <thead><tr><th scope="col"><span className="sr-only">Who</span></th><th scope="col">Real balances</th><th scope="col">{outcome === 'committed' ? 'Copy, now real' : run?.copy && outcome === 'reverted' ? 'Copy, thrown away' : 'Working copy'}</th></tr></thead>
          <tbody>
            {(Object.keys(PEOPLE) as Person[]).map((p) => (
              <tr key={p}>
                <th scope="row">{PEOPLE[p]}</th>
                <td><Balance value={real[p]} total={total} /></td>
                <td className="copy">{run?.copy ? <Balance value={run.copy[p]} total={total} changed={run.copy[p] !== real[p]} /> : <span className="none">None</span>}</td>
              </tr>
            ))}
          </tbody>
        </table>
        <ol className="gates">
          {([['Is this really from Bob?', 'His signature must match the transaction'], ['Pay, on a copy', 'The real balances are not touched'], ['Did Alice sign exactly this?', 'Same amount, same person, not used before'], ['Keep the copy, or throw it away', 'All of it or none of it']] as const).map(([title, text], i) => {
            const mark = run?.marks[i] ?? 'wait'
            const word = i === 3 && mark === 'passed' ? 'Kept' : i === 3 && mark === 'failed' ? 'Thrown away' : { wait: '', now: 'Now', passed: i === 1 ? 'Done' : 'Yes', failed: i === 1 ? 'Not enough' : 'No', skipped: 'Not reached' }[mark]
            return <li key={title} data-mark={mark}><div><h3>{title}</h3><p>{text}</p></div><span>{word}</span></li>
          })}
        </ol>
        <p className="guide-more">
          {over && view.steps > 0 ? `${count(view.steps)} instructions ran, using ${count(view.fuelUsed)} fuel. ` : over ? 'No instructions ran. ' : 'This is the real engine, not a recording. '}
          <Link href="/playground?example=approval">Read the contract</Link>
        </p>
      </div>
    </main>
  )
}
