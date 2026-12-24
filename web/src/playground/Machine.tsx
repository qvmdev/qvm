import { useRef } from 'react'
import type { View } from '../engine'
import { count, short } from '../format'
import type { PlaygroundState } from './usePlayground'

/** Shows a word, and whose address it is when it is one we know. */
function Word({ value, who }: { value: string; who: Map<string, string> }) {
  const name = who.get(value)
  return <span className="word" title={value}>{name ? <b>@{name}</b> : null} {short(value)}</span>
}

const Change = ({ from, to, who }: { from: string; to: string; who: Map<string, string> }) =>
  from === to ? <Word value={to} who={who} /> : <><s><Word value={from} who={who} /></s> <ins><Word value={to} who={who} /></ins></>

export function MachinePanel({ p }: { p: PlaygroundState }) {
  const { view } = p
  const who = new Map(view.accounts.map((a) => [a.address, a.name]))
  const previous = useRef<[View, View]>([view, view])
  if (previous.current[1] !== view) previous.current = [previous.current[1], view]
  const before = previous.current[0]
  const fuel = view.fuelLimit ? view.fuelUsed / view.fuelLimit : 0
  const live = view.status === 'running'

  return (
    <div className="panel-body">
      <section>
        <h2>Registers</h2>
        <dl className="registers">
          {([['PC', view.pc, 'Next instruction'], ['LINE', view.line ?? '–', 'Source line'], ['SP', view.stack.length, 'Values on the stack'], ['RP', view.calls.length, 'Calls to return from'], ['MEM', view.memory.length, 'Words of memory in use'], ['STEPS', count(view.steps), 'Instructions run']] as const).map(([name, value, title]) => (
            <div key={name} title={title}><dt>{name}</dt><dd>{value}</dd></div>
          ))}
        </dl>
        <div className="fuel">
          <span>Fuel</span><span>{count(view.fuelUsed)} of {count(view.fuelLimit)}</span>
          <div className="meter" role="meter" aria-label="Fuel used" aria-valuenow={view.fuelUsed} aria-valuemin={0} aria-valuemax={view.fuelLimit}><i style={{ width: `${Math.min(100, fuel * 100)}%` }} /></div>
        </div>
      </section>

      <section>
        <div className="row-head"><h2>Stack</h2><span className="hint">top first</span></div>
        {view.stack.length === 0 ? <p className="hint">Empty</p> : (
          <ol className="stack">
            {view.stack.map((value, i) => ({ value, i })).reverse().slice(0, 40).map(({ value, i }) => (
              <li key={i} className={before.stack[i] === value ? undefined : 'fresh'}><span className="index">{view.stack.length - i}</span><Word value={value} who={who} /></li>
            ))}
            {view.stack.length > 40 && <li className="hint">and {view.stack.length - 40} more</li>}
          </ol>
        )}
      </section>

      <section>
        <h2>Memory</h2>
        {view.memory.length === 0 ? <p className="hint">Not used</p> : (
          <div className="memory">
            {view.memory.slice(0, 128).map((value, i) => (
              <div key={i} className={before.memory[i] === value ? undefined : 'fresh'} title={`${i}: ${value}`}><span>{i}</span>{short(value, 5, 0)}</div>
            ))}
            {view.memory.length > 128 && <p className="hint">and {view.memory.length - 128} more</p>}
          </div>
        )}
      </section>

      <section>
        <div className="row-head"><h2>Contract state</h2><button className="text" onClick={p.resetState}>Reset state</button></div>
        {p.dirty && <p className="hint">The contract was edited. The next run deploys it to a fresh state.</p>}
        {view.state.length === 0 ? <p className="hint">No slots</p> : (
          <table className="cells"><tbody>
            {view.state.map((c) => (
              <tr key={c.key} className={c.committed === c.pending ? undefined : live ? 'pending' : 'changed'}>
                <th scope="row" title={`Slot ${c.key}`}>{c.name ?? `slot ${short(c.key)}`}</th><td><Change from={c.committed} to={c.pending} who={who} /></td>
              </tr>
            ))}
          </tbody></table>
        )}
      </section>

      <section>
        <h2>Balances</h2>
        <table className="cells"><tbody>
          {view.accounts.map((a) => (
            <tr key={a.name} className={a.committed === a.pending ? undefined : live ? 'pending' : 'changed'}>
              <th scope="row" title={a.address}>{a.name}</th><td><Change from={a.committed} to={a.pending} who={new Map()} /></td>
            </tr>
          ))}
        </tbody></table>
        <p className="root" title={view.stateRoot}><span>Committed state root</span><code>{short(view.stateRoot, 14, 8)}</code></p>
        {live && <p className="hint">Changes shown here are pending until HALT.</p>}
      </section>
    </div>
  )
}
