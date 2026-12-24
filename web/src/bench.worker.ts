import { type Operation, type Scheme, loadEngine } from './engine'

export interface Job { operation: Operation; scheme: Scheme }

// Timing happens here so that the page stays responsive and cannot disturb it.
addEventListener('message', async ({ data }: MessageEvent<{ jobs: Job[]; budget: number }>) => {
  try {
    const engine = await loadEngine()
    for (const job of data.jobs) {
      postMessage({ type: 'start', job })
      postMessage({ type: 'result', result: engine.bench(job.operation, job.scheme, data.budget) })
    }
    postMessage({ type: 'done' })
  } catch (error) {
    postMessage({ type: 'error', message: error instanceof Error ? error.message : String(error) })
  }
})
