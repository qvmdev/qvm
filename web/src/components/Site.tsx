import { type ReactNode, useEffect, useState } from 'react'
import { Link, useLocation } from 'wouter'
import { LINKS } from '../links'
import { Logo } from './Logo'

const PAGES = [['/playground', 'Playground'], ['/benchmarks', 'Benchmarks'], ['/docs', 'Documentation']] as const

export function Header({ children }: { children?: ReactNode }) {
  const [path] = useLocation()
  const [open, setOpen] = useState(false)
  useEffect(() => setOpen(false), [path])
  return (
    <header className="site-header">
      <Link href="/" className="brand" aria-label="QVM home"><Logo size={22} /></Link>
      <button className="menu-button" aria-expanded={open} aria-controls="site-nav" onClick={() => setOpen(!open)}>{open ? 'Close' : 'Menu'}</button>
      <nav id="site-nav" className={open ? 'open' : undefined} aria-label="Main">
        {PAGES.map(([href, label]) => (
          <Link key={href} href={href} aria-current={path.startsWith(href) ? 'page' : undefined}>{label}</Link>
        ))}
      </nav>
      {children}
      <div className="social">
        {LINKS.map((l) => (
          <a key={l.name} href={l.href} aria-label={l.label} title={l.label} rel="noopener"><svg viewBox="0 0 24 24" width="19" height="19" fill="currentColor" aria-hidden="true"><path d={l.icon} /></svg></a>
        ))}
      </div>
    </header>
  )
}

export const Footer = () => (
  <footer className="site-footer">
    <p>QVM 0.1.0. Open source under Apache-2.0. An experiment, not audited, and not connected to any network.</p>
    <nav aria-label="Footer">
      <Link href="/docs/security">Limits and security</Link>
      <Link href="/docs/cli">Command line</Link>
      <Link href="/docs/language">Language</Link>
      {LINKS.map((l) => <a key={l.name} href={l.href} aria-label={l.label} rel="noopener">{l.name}</a>)}
    </nav>
  </footer>
)

/** Sets the tab title and starts each page at the top. */
export function usePage(title: string) {
  useEffect(() => { document.title = title === 'QVM' ? 'QVM: contracts that check post-quantum signatures' : `${title} · QVM` }, [title])
}
