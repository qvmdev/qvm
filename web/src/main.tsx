import '@fontsource-variable/inter-tight/wght.css'
import '@fontsource-variable/jetbrains-mono/wght.css'
import './styles.css'
import { type ComponentType, StrictMode, Suspense, lazy, useState } from 'react'
import { flushSync } from 'react-dom'
import { createRoot } from 'react-dom/client'
import { type AroundNavHandler, Link, Route, Router, Switch } from 'wouter'
import { Header, usePage } from './components/Site'
import { Home } from './pages/Home'

/** A page in its own file. Once `load` has finished it renders at once, without a loading state. */
function page(get: () => Promise<{ default: ComponentType }>) {
  let ready: ComponentType | undefined
  const load = () => get().then((m) => { ready = m.default; return m })
  const Later = lazy(load)
  return {
    load,
    Page: () => {
      const [Component] = useState(() => ready ?? Later)
      return <Component />
    },
  }
}
const pages = {
  playground: page(() => import('./playground/Playground')),
  benchmarks: page(() => import('./pages/Benchmarks')),
  docs: page(() => import('./pages/Docs')),
}
/** Fetches the code behind an address on this site, if it has any of its own. */
const prepare = (path: string) => pages[path.split(/[/?#]/)[1] as keyof typeof pages]?.load().catch(() => {})

// Start fetching as soon as someone looks like they are about to follow a link.
for (const event of ['pointerover', 'focusin', 'touchstart']) {
  addEventListener(event, (e) => {
    const href = (e.target as Element).closest?.('a[href^="/"]')?.getAttribute('href')
    if (href) prepare(href)
  }, { passive: true })
}

let latest = 0
/** Fades from one page to the next where the browser can, once the next one is ready. */
const move: AroundNavHandler = async (navigate, to, options) => {
  const turn = ++latest
  const go = () => {
    const leaving = to.split(/[?#]/)[0] !== location.pathname
    flushSync(() => navigate(to, options))
    if (leaving && !location.hash) scrollTo({ top: 0, behavior: 'instant' })
  }
  await Promise.race([prepare(to), new Promise((done) => setTimeout(done, 600))])
  // Someone who clicked twice wants the second page, whichever was ready first.
  if (turn !== latest) return
  if (!document.startViewTransition || matchMedia('(prefers-reduced-motion: reduce)').matches) return go()
  // A second click before the first fade ends cancels it, which is fine.
  document.startViewTransition(go).ready.catch(() => {})
}

function NotFound() {
  usePage('Page not found')
  return (
    <>
      <Header />
      <main className="wrap page-head"><h1>There is nothing here.</h1><p><Link href="/">Go to the home page</Link></p></main>
    </>
  )
}

const App = () => (
  <Router aroundNav={move}>
    <Suspense fallback={<Header />}>
      <Switch>
        <Route path="/" component={Home} />
        <Route path="/playground/:tab?" component={pages.playground.Page} />
        <Route path="/benchmarks" component={pages.benchmarks.Page} />
        <Route path="/docs/:slug?" component={pages.docs.Page} />
        <Route component={NotFound} />
      </Switch>
    </Suspense>
  </Router>
)

createRoot(document.getElementById('root')!).render(<StrictMode><App /></StrictMode>)
