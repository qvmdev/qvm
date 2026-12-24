import { useMemo } from 'react'
import { tokenize } from '../lang'

export function Code({ source, current, numbers = false }: { source: string; current?: number | null; numbers?: boolean }) {
  const lines = useMemo(() => source.replace(/\n$/, '').split('\n').map(tokenize), [source])
  return (
    <pre className={numbers ? 'code numbered' : 'code'}>
      {lines.map((tokens, i) => (
        <span key={i} className={i + 1 === current ? 'line now' : 'line'}>
          {tokens.map((t, j) => <span key={j} className={`t-${t.kind}`}>{t.text}</span>)}
          {'\n'}
        </span>
      ))}
    </pre>
  )
}
