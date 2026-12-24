import '@fontsource-variable/inter-tight/wght.css'
import '@fontsource-variable/jetbrains-mono/wght.css'
import './styles.css'
import { StrictMode, Suspense, lazy, useEffect } from 'react'
import { createRoot } from 'react-dom/client'
import { Link, Route, Switch, useLocation } from 'wouter'
import { Header, usePage } from './components/Site'
import { Home } from './pages/Home'

const Playground = lazy(() => import('./playground/Playground'))
const Benchmarks = lazy(() => import('./pages/Benchmarks'))
const Docs = lazy(() => import('./pages/Docs'))

function NotFound() {
  usePage('Page not found')
  return (
    <>
      <Header />
      <main className="wrap page-head"><h1>There is nothing here.</h1><p><Link href="/">Go to the home page</Link></p></main>
    </>
  )
}

function App() {
  const [path] = useLocation()
  useEffect(() => { if (!location.hash) scrollTo(0, 0) }, [path])
  return (
    <Suspense fallback={<Header />}>
      <Switch>
        <Route path="/" component={Home} />
        <Route path="/playground/:tab?" component={Playground} />
        <Route path="/benchmarks" component={Benchmarks} />
        <Route path="/docs/:slug?" component={Docs} />
        <Route component={NotFound} />
      </Switch>
    </Suspense>
  )
}

createRoot(document.getElementById('root')!).render(<StrictMode><App /></StrictMode>)
