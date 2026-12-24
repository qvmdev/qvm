import type { AccountSetup, Scheme, Tamper } from '../engine'
import { SCHEMES, SCHEME_NAMES } from '../engine'
import type { PlaygroundState } from './usePlayground'

const replaceAt = <T,>(list: T[], i: number, value: T) => list.map((v, j) => (j === i ? value : v))
const removeAt = <T,>(list: T[], i: number) => list.filter((_, j) => j !== i)

const Remove = ({ label, onClick, disabled }: { label: string; onClick: () => void; disabled?: boolean }) => (
  <button className="icon" aria-label={label} title={label} onClick={onClick} disabled={disabled}>×</button>
)

const TAMPER: [Tamper, string][] = [
  ['none', 'Leave it as signed'],
  ['signature', "Damage the sender's signature"],
  ['witness', 'Damage the first witness'],
  ['value', 'Raise the amount sent by 1'],
  ['argument', 'Raise argument 0 by 1'],
]

export function TransactionPanel({ p }: { p: PlaygroundState }) {
  const { accounts, contractBalance, transaction: tx } = p.draft.scenario
  const account = (i: number, change: Partial<AccountSetup>) => p.setWorld({ accounts: replaceAt(accounts, i, { ...accounts[i], ...change }) })
  const addAccount = () => {
    const name = ['alice', 'bob', 'carol', 'dave', 'erin', 'frank'].find((n) => !p.names.includes(n)) ?? `account_${accounts.length}`
    p.setWorld({ accounts: [...accounts, { name, scheme: 'ml-dsa-44', balance: '100' }] })
  }
  // A transaction may not go on naming an account that is gone.
  const removeAccount = (i: number) => {
    const left = removeAt(accounts, i)
    const { name } = accounts[i]
    p.setWorld({
      accounts: left,
      transaction: { ...tx, from: tx.from === name ? left[0].name : tx.from, witnesses: tx.witnesses.filter((w) => w.by !== name) },
    })
  }

  return (
    <div className="panel-body">
      <section>
        <h2>Transaction</h2>
        <label className="field"><span>From</span>
          <select value={tx.from} onChange={(e) => p.setTransaction({ from: e.target.value })}>
            {p.names.map((n) => <option key={n}>{n}</option>)}
          </select>
        </label>
        <label className="field"><span>Amount sent</span>
          <input value={tx.value} inputMode="numeric" onChange={(e) => p.setTransaction({ value: e.target.value })} />
        </label>
        <label className="field"><span>Fuel limit</span>
          <input type="number" min={0} max={10_000_000} value={tx.fuelLimit}
            onChange={(e) => p.setTransaction({ fuelLimit: Math.max(0, Math.trunc(Number(e.target.value) || 0)) })} />
        </label>
      </section>

      <section>
        <div className="row-head"><h3>Arguments</h3><button className="text" disabled={tx.args.length >= 16} onClick={() => p.setTransaction({ args: [...tx.args, '0'] })}>Add</button></div>
        {tx.args.length === 0 && <p className="hint">None. A contract reads them with ARG.</p>}
        {tx.args.map((arg, i) => (
          <div className="item" key={i}>
            <span className="index">{i}</span>
            <input aria-label={`Argument ${i}`} value={arg} onChange={(e) => p.setTransaction({ args: replaceAt(tx.args, i, e.target.value) })} />
            <Remove label={`Remove argument ${i}`} onClick={() => p.setTransaction({ args: removeAt(tx.args, i) })} />
          </div>
        ))}
      </section>

      <section>
        <div className="row-head"><h3>Witnesses</h3><button className="text" disabled={tx.witnesses.length >= 8} onClick={() => p.setTransaction({ witnesses: [...tx.witnesses, { by: p.names[0] }] })}>Add</button></div>
        {tx.witnesses.length === 0 && <p className="hint">None. A witness is an extra signature for the contract to check.</p>}
        {tx.witnesses.length > 0 && <p className="hint">Who signs, and what they sign.</p>}
        {tx.witnesses.map((w, i) => (
          <div className="item witness" key={i}>
            <span className="index">{i}</span>
            <select aria-label={`Witness ${i} signer`} value={w.by} onChange={(e) => p.setTransaction({ witnesses: replaceAt(tx.witnesses, i, { ...w, by: e.target.value }) })}>
              {p.names.map((n) => <option key={n}>{n}</option>)}
            </select>
            <select aria-label={`What witness ${i} signs`} value={w.over ? 'values' : 'tx'}
              onChange={(e) => p.setTransaction({ witnesses: replaceAt(tx.witnesses, i, e.target.value === 'tx' ? { by: w.by } : { by: w.by, over: [...tx.args.slice(0, 8), '0'].slice(0, Math.max(1, Math.min(8, tx.args.length))) }) })}>
              <option value="tx">this transaction</option>
              <option value="values">a hash of values</option>
            </select>
            <Remove label={`Remove witness ${i}`} onClick={() => p.setTransaction({ witnesses: removeAt(tx.witnesses, i) })} />
            {w.over && (
              <input className="wide" aria-label={`Values that witness ${i} signs, separated by commas`} value={w.over.join(',')}
                onChange={(e) => p.setTransaction({ witnesses: replaceAt(tx.witnesses, i, { ...w, over: e.target.value.split(',') }) })} />
            )}
          </div>
        ))}
      </section>

      <section>
        <label className="field stacked"><span>After signing</span>
          <select value={p.tamper} onChange={(e) => p.setTamper(e.target.value as Tamper)}>
            {TAMPER.map(([value, label]) => (
              <option key={value} value={value} disabled={(value === 'witness' && !tx.witnesses.length) || (value === 'argument' && !tx.args.length)}>{label}</option>
            ))}
          </select>
        </label>
      </section>

      <section>
        <div className="row-head"><h2>Accounts</h2><button className="text" disabled={accounts.length >= 16} onClick={addAccount}>Add</button></div>
        <p className="hint">Real keys, made in this tab. Changing anything here starts a new world.</p>
        {accounts.map((a, i) => (
          <div className="item account" key={a.name}>
            <span className="name">{a.name}</span>
            <select aria-label={`${a.name}'s signature scheme`} value={a.scheme} onChange={(e) => account(i, { scheme: e.target.value as Scheme })}>
              {SCHEMES.map((s) => <option key={s} value={s}>{SCHEME_NAMES[s]}</option>)}
            </select>
            <input aria-label={`${a.name}'s balance`} inputMode="numeric" value={a.balance} onChange={(e) => account(i, { balance: e.target.value })} />
            <Remove label={`Remove ${a.name}`} disabled={accounts.length < 2} onClick={() => removeAccount(i)} />
          </div>
        ))}
        <div className="item account">
          <span className="name">contract</span><span className="hint">holds</span>
          <input aria-label="The contract's balance" inputMode="numeric" value={contractBalance} onChange={(e) => p.setWorld({ contractBalance: e.target.value })} />
        </div>
      </section>
    </div>
  )
}
