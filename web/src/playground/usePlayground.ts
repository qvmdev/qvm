import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import type { Deployed, Diagnostic, Engine, Receipt, Scenario, Tamper, TransactionRequest, View } from '../engine'
import { EXAMPLES, type Example } from '../examples'

/** Instructions a second. Infinity runs as many as fit in each frame. */
export const SPEEDS = [['Slow', 3], ['Normal', 14], ['Fast', 60], ['Instant', Infinity]] as const
const STEPS_PER_FRAME = 20_000
const STORE = 'qvm-playground-1'

interface Draft { example: string; source: string; scenario: Scenario }

const fromExample = (e: Example): Draft => ({ example: e.id, source: e.source, scenario: structuredClone(e.scenario) })

function restore(): Draft {
  const wanted = EXAMPLES.find((e) => e.id === new URLSearchParams(location.search).get('example'))
  if (wanted) return fromExample(wanted)
  try {
    const saved = JSON.parse(localStorage.getItem(STORE) ?? '') as Draft
    if (typeof saved.source === 'string' && Array.isArray(saved.scenario.accounts) && Array.isArray(saved.scenario.transaction.args)) return saved
  } catch { /* nothing saved, or not readable */ }
  return fromExample(EXAMPLES[0])
}

/** The parts of a draft that decide what is deployed. The transaction is not one of them. */
const deploymentKey = ({ source, scenario }: Draft) => JSON.stringify([source, scenario.accounts, scenario.contractBalance])

export function usePlayground(engine: Engine) {
  const [session] = useState(engine.session)
  const [draft, setDraft] = useState(restore)
  const [view, setView] = useState<View>(session.view)
  const [deployed, setDeployed] = useState<Deployed & { key: string }>()
  const [playing, setPlaying] = useState(false)
  const [speed, setSpeed] = useState<number>(14)
  const [tamper, setTamper] = useState<Tamper>('none')
  const [breakpoints, setBreakpoints] = useState<number[]>([])
  /** A problem with the setup or the request, rather than with the source. */
  const [problem, setProblem] = useState<string>()
  const [receiptText, setReceiptText] = useState<string>()
  const latest = useRef({ draft, breakpoints })
  latest.current = { draft, breakpoints }

  const key = deploymentKey(draft)
  const dirty = deployed?.key !== key
  const names = useMemo(() => draft.scenario.accounts.map((a) => a.name), [draft.scenario.accounts])
  const errors = useMemo<Diagnostic[]>(() => {
    const result = engine.check(draft.source, names)
    return result.ok ? [] : result.errors
  }, [engine, draft.source, names])

  const refresh = useCallback(() => {
    setView(session.view())
    setReceiptText(session.receipt())
  }, [session])

  const deploy = useCallback((next: Draft) => {
    const result = session.deploy(next.source, next.scenario)
    if (result.ok) {
      setDeployed({ ...result.value, key: deploymentKey(next) })
      setProblem(undefined)
      refresh()
    } else {
      setProblem(result.errors.find((e) => e.line === 0)?.message)
    }
    return result.ok
  }, [session, refresh])

  // Deploy whatever was restored, so that the panels have something real to show.
  useEffect(() => { deploy(latest.current.draft) }, [deploy])
  useEffect(() => {
    const timer = setTimeout(() => { try { localStorage.setItem(STORE, JSON.stringify(draft)) } catch { /* private browsing */ } }, 400)
    return () => clearTimeout(timer)
  }, [draft])

  /** Signs and starts a new transaction, deploying first if the contract changed. */
  const begin = useCallback(() => {
    setProblem(undefined)
    const { draft } = latest.current
    if (dirty && !deploy(draft)) return false
    try {
      session.begin(draft.scenario.transaction, tamper)
    } catch (error) {
      setProblem(error instanceof Error ? error.message : String(error))
      return false
    }
    refresh()
    return true
  }, [dirty, deploy, refresh, session, tamper])

  const advance = useCallback((count: number) => {
    const stopped = session.step(count, latest.current.breakpoints)
    refresh()
    return stopped || session.view().status !== 'running'
  }, [session, refresh])

  useEffect(() => {
    if (!playing) return
    if (speed === Infinity) {
      let frame = requestAnimationFrame(function loop() {
        if (advance(STEPS_PER_FRAME)) setPlaying(false)
        else frame = requestAnimationFrame(loop)
      })
      return () => cancelAnimationFrame(frame)
    }
    const timer = setInterval(() => { if (advance(1)) setPlaying(false) }, 1000 / speed)
    return () => clearInterval(timer)
  }, [playing, speed, advance])

  const run = () => {
    if (view.status === 'running') return setPlaying(true)
    if (!begin()) return
    const now = session.view()
    setPlaying(now.status === 'running' && !(now.line && breakpoints.includes(now.line)))
  }
  const step = () => {
    if (playing) return
    if (view.status === 'running') advance(1)
    else begin()
  }
  const stop = () => { setPlaying(false); setProblem(undefined); session.clear(); refresh() }
  const resetState = () => { setPlaying(false); setProblem(undefined); session.reset(); refresh() }

  /** Changes the starting world. This always starts again from a clean state. */
  const setWorld = (change: Partial<Pick<Scenario, 'accounts' | 'contractBalance' | 'transaction'>>) => {
    setPlaying(false)
    const next = { ...draft, scenario: { ...draft.scenario, ...change } }
    setDraft(next)
    deploy(next)
  }
  const load = (example: Example) => {
    setPlaying(false)
    setTamper('none')
    setBreakpoints([])
    const next = fromExample(example)
    setDraft(next)
    deploy(next)
  }

  return {
    draft, view, deployed, dirty, errors, problem, playing, speed, tamper, breakpoints, names, receiptText,
    receipt: useMemo(() => (receiptText ? (JSON.parse(receiptText) as Receipt) : undefined), [receiptText]),
    setSource: (source: string) => setDraft((d) => (d.source === source ? d : { ...d, source })),
    setTransaction: (change: Partial<TransactionRequest>) =>
      setDraft((d) => ({ ...d, scenario: { ...d.scenario, transaction: { ...d.scenario.transaction, ...change } } })),
    setWorld, setSpeed, setTamper, setBreakpoints, load, run, step, stop, resetState, pause: () => setPlaying(false),
  }
}
export type PlaygroundState = ReturnType<typeof usePlayground>
