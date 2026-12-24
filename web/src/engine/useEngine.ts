import { useEffect, useState } from 'react'
import { type Engine, loadEngine } from './index'

let ready: Engine | undefined

/** The engine once it has loaded. `failed` is set if this browser cannot run it. */
export function useEngine(): { engine?: Engine; failed: boolean } {
  const [state, setState] = useState({ engine: ready, failed: false })
  useEffect(() => {
    if (ready) return
    let current = true
    loadEngine().then(
      (engine) => {
        ready = engine
        if (current) setState({ engine, failed: false })
      },
      (error) => {
        console.error('The QVM engine did not load.', error)
        if (current) setState({ engine: undefined, failed: true })
      },
    )
    return () => { current = false }
  }, [])
  return state
}
