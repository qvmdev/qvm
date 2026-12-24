import { Marked } from 'marked'
import { type MouseEvent, useEffect, useMemo } from 'react'
import { Link, Redirect, useLocation, useParams } from 'wouter'
import { Footer, Header, usePage } from '../components/Site'
import { tokenize } from '../lang'

const files = import.meta.glob<string>('../../../docs/*.md', { query: '?raw', import: 'default', eager: true })
const SECTIONS: [string, string[]][] = [
  ['Start here', ['getting-started', 'playground']],
  ['Writing contracts', ['language', 'instructions', 'execution', 'transactions']],
  ['Reference', ['receipts', 'cli', 'benchmarks']],
  ['About', ['security', 'development']],
]
const ORDER = SECTIONS.flatMap(([, slugs]) => slugs)
const text = (slug: string) => files[`../../../docs/${slug}.md`]
const title = (slug: string) => /^# (.+)/.exec(text(slug))?.[1] ?? slug

const escape = (s: string) => s.replace(/[&<>"]/g, (c) => `&#${c.charCodeAt(0)};`)
const slugify = (s: string) => s.toLowerCase().replace(/<[^>]+>|`/g, '').replace(/[^\w]+/g, '-').replace(/^-|-$/g, '')

const marked = new Marked({
  renderer: {
    heading({ tokens, depth }) {
      const html = this.parser.parseInline(tokens)
      return depth === 1 ? `<h1>${html}</h1>` : `<h${depth} id="${slugify(html)}">${html}</h${depth}>`
    },
    code({ text, lang }) {
      const body = lang === 'qvm' ? text.split('\n').map((l) => tokenize(l).map((t) => `<span class="t-${t.kind}">${escape(t.text)}</span>`).join('')).join('\n') : escape(text)
      return `<pre class="code" tabindex="0">${body}</pre>`
    },
    // Files link to each other as `other.md` so that they also work on a code host.
    link({ href, tokens }) {
      const local = /^([\w-]+)\.md(#.*)?$/.exec(href)
      return `<a href="${escape(local ? `/docs/${local[1]}${local[2] ?? ''}` : href)}">${this.parser.parseInline(tokens)}</a>`
    },
    table(token) {
      const row = (cells: typeof token.header, tag: string) => `<tr>${cells.map((c) => `<${tag}>${this.parser.parseInline(c.tokens)}</${tag}>`).join('')}</tr>`
      return `<div class="scroll" tabindex="0"><table><thead>${row(token.header, 'th')}</thead><tbody>${token.rows.map((r) => row(r, 'td')).join('')}</tbody></table></div>`
    },
  },
})

export default function Docs() {
  const { slug = 'getting-started' } = useParams()
  const [, navigate] = useLocation()
  const known = ORDER.includes(slug)
  usePage(known ? title(slug) : 'Documentation')
  const html = useMemo(() => (known ? (marked.parse(text(slug)) as string) : ''), [slug, known])
  const headings = useMemo(() => [...html.matchAll(/<h2 id="([^"]+)">(.*?)<\/h2>/g)].map((m) => ({ id: m[1], label: m[2].replace(/<[^>]+>/g, '') })), [html])
  useEffect(() => { document.getElementById(location.hash.slice(1))?.scrollIntoView() }, [html])
  if (!known) return <Redirect to="/docs" replace />

  // Links inside the text are plain HTML, so route the local ones here.
  const follow = (e: MouseEvent) => {
    const href = (e.target as HTMLElement).closest('a')?.getAttribute('href')
    if (!href?.startsWith('/') || e.ctrlKey || e.metaKey || e.shiftKey || e.button) return
    e.preventDefault()
    navigate(href)
  }
  const at = ORDER.indexOf(slug)
  return (
    <>
      <Header />
      <div className="docs">
        <nav className="docs-nav" aria-label="Documentation">
          <select aria-label="Choose a page" value={slug} onChange={(e) => navigate(`/docs/${e.target.value}`)}>{ORDER.map((s) => <option key={s} value={s}>{title(s)}</option>)}</select>
          {SECTIONS.map(([name, slugs]) => (
            <div key={name}><h2>{name}</h2>{slugs.map((s) => <Link key={s} href={`/docs/${s}`} aria-current={s === slug ? 'page' : undefined}>{title(s)}</Link>)}</div>
          ))}
        </nav>
        <main>
          <article key={slug} className="prose" onClick={follow} dangerouslySetInnerHTML={{ __html: html }} />
          <nav className="docs-next" aria-label="More documentation">
            {at > 0 && <Link href={`/docs/${ORDER[at - 1]}`}><span>Previous</span>{title(ORDER[at - 1])}</Link>}
            {at < ORDER.length - 1 && <Link href={`/docs/${ORDER[at + 1]}`} className="next"><span>Next</span>{title(ORDER[at + 1])}</Link>}
          </nav>
        </main>
        <nav className="docs-toc" aria-label="On this page">{headings.length > 1 && headings.map((h) => <a key={h.id} href={`#${h.id}`}>{h.label}</a>)}</nav>
      </div>
      <Footer />
    </>
  )
}
