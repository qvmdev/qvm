// The built site in a real browser. Needs `npm run build` first, and Google Chrome.
// Set SITE_URL to test a deployed copy instead.
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { after, before, describe, test } from 'node:test'
import { chromium } from 'playwright-core'
import { preview } from 'vite'

let server, browser, base
const problems = []

before(async () => {
  base = process.env.SITE_URL
  if (!base) {
    server = await preview({ preview: { port: 0, host: '127.0.0.1' }, logLevel: 'error' })
    base = `http://127.0.0.1:${server.httpServer.address().port}`
  }
  browser = await chromium.launch({ channel: 'chrome' })
})
after(async () => {
  await browser?.close()
  await server?.close()
})

/** Opens a page in a clean profile. Anything the browser complains about fails the run. */
async function open(path, viewport = { width: 1440, height: 900 }, options) {
  const context = await browser.newContext({ viewport, acceptDownloads: true, ...options })
  const page = await context.newPage()
  page.setDefaultTimeout(10_000)
  page.on('console', (m) => ['error', 'warning'].includes(m.type()) && problems.push(`${path}: ${m.text()}`))
  page.on('pageerror', (e) => problems.push(`${path}: ${e.message}`))
  await page.goto(base + path)
  return page
}
async function playground(example, viewport) {
  const page = await open(`/playground?example=${example}`, viewport)
  await page.getByLabel('Speed').selectOption('Instant')
  return page
}
const run = (page) => page.getByRole('button', { name: 'Run', exact: true }).click()
const status = (page, text) => page.locator('.status', { hasText: text }).waitFor()
const row = (page, name) => page.locator('.pane-machine tr', { has: page.getByRole('rowheader', { name, exact: true }) }).locator('td').innerText()
const root = (page) => page.locator('.root').getAttribute('title')
const choose = (page, tamper) => page.getByLabel('After signing').selectOption(tamper)
const until = async (check, message) => {
  for (let i = 0; i < 60; i++) {
    if (await check()) return
    await new Promise((r) => setTimeout(r, 100))
  }
  assert.fail(message)
}

describe('site', { concurrency: 4 }, () => {
  test('a signed withdrawal commits and its receipt can be checked', async () => {
    const page = await playground('vault')
    const start = await root(page)
    await run(page)
    await status(page, 'Committed')
    assert.match(await row(page, 'bob'), /100.*350/s)
    assert.notEqual(await root(page), start)
    await page.getByText('valid ml-dsa-44 signature').waitFor()

    await page.getByRole('tab', { name: 'Receipt' }).click()
    const [download] = await Promise.all([page.waitForEvent('download'), page.getByRole('button', { name: 'Download receipt' }).click()])
    const text = readFileSync(await download.path(), 'utf8')
    const receipt = JSON.parse(text)
    assert.deepEqual([receipt.outcome.status, receipt.stateRootAfter], ['committed', await root(page)])
    const check = (body) => page.locator('input[type=file]').setInputFiles({ name: 'r.json', mimeType: 'application/json', buffer: Buffer.from(body) })
    await check(text)
    await page.getByText('r.json matches a fresh run.').waitFor()
    await check(text.replace('"steps": 24', '"steps": 23'))
    await page.getByText('r.json does not match a fresh run.').waitFor()
    await check('hello')
    await page.getByText('not a QVM receipt').waitFor()
    await page.context().close()
  })

  test('tampering never changes committed state', async () => {
    const page = await playground('vault')
    const start = await root(page)
    for (const [tamper, outcome] of [['signature', 'Rejected'], ['value', 'Rejected'], ['argument', 'Rejected'], ['witness', 'Reverted']]) {
      await choose(page, tamper)
      await run(page)
      await status(page, outcome)
      assert.equal(await root(page), start, tamper)
      assert.equal((await row(page, 'bob')).trim(), '100')
    }
    await page.context().close()
  })

  test('step, breakpoint, continue, pause and reset', async () => {
    const page = await playground('fibonacci')
    const steps = () => page.locator('.registers div', { hasText: 'STEPS' }).locator('dd').innerText()
    const step = page.getByRole('button', { name: 'Step', exact: true })
    await step.click()
    assert.equal(await steps(), '0')
    for (let i = 0; i < 3; i++) await step.click()
    assert.equal(await steps(), '3')
    assert.equal(await page.locator('.memory div').count(), 2)

    // `ADD 1` runs once each time round the loop.
    const target = page.locator('.cm-line', { hasText: /^\s*ADD 1$/ })
    await target.scrollIntoViewIfNeeded()
    const line = await target.boundingBox()
    const gutter = await page.locator('.cm-breakpoints').boundingBox()
    await page.mouse.click(gutter.x + 8, line.y + 8)
    await page.locator('.cm-breakpoints .cm-dot:visible').last().waitFor()
    for (const top of ['2', '3']) {
      await page.getByRole('button', { name: 'Continue' }).click()
      await until(async () => (await page.locator('.pane-machine .stack li').first().innerText()).trim().endsWith(top), `stopped with ${top} on the stack`)
      await status(page, 'Paused')
    }
    const again = await target.boundingBox()
    await page.mouse.click(gutter.x + 8, again.y + 8)
    await page.getByLabel('Speed').selectOption('Slow')
    await page.getByRole('button', { name: 'Continue' }).click()
    await page.getByRole('button', { name: 'Pause' }).click()
    const paused = await steps()
    await page.waitForTimeout(700)
    assert.equal(await steps(), paused)
    await page.getByRole('button', { name: 'Reset', exact: true }).click()
    await status(page, 'Ready')
    assert.equal(await steps(), '0')
    await page.keyboard.press('Control+Enter')
    await page.getByRole('button', { name: 'Pause' }).waitFor()
    await page.context().close()
  })

  test('state carries over, and resets', async () => {
    const page = await playground('counter')
    for (const count of ['1', '2', '3']) {
      await run(page)
      await until(async () => (await row(page, 'count')).trim().endsWith(count), `count is ${count}`)
    }
    await page.getByRole('button', { name: 'Reset state' }).click()
    assert.equal((await row(page, 'count')).trim(), '0')
    await page.context().close()
  })

  test('mistakes stop a run until they are fixed, and edits survive a reload', async () => {
    const page = await playground('counter')
    const line = page.locator('.cm-line', { hasText: 'ADD 1' })
    await line.click()
    await page.keyboard.press('Home')
    await page.keyboard.type('X')
    await page.getByRole('tab', { name: 'Problems (1)' }).click()
    await page.getByText('unknown instruction `XADD`. Did you mean `ADD`?').first().waitFor()
    assert.equal(await page.getByRole('button', { name: 'Run', exact: true }).isDisabled(), true)
    await page.keyboard.press('Escape')
    await line.or(page.locator('.cm-line', { hasText: 'XADD' })).first().click()
    await page.keyboard.press('Home')
    await page.keyboard.press('Delete')
    await page.keyboard.press('End')
    await page.keyboard.type('0')
    await run(page)
    await until(async () => (await row(page, 'count')).trim().endsWith('10'), 'the edited contract adds 10')
    await page.waitForTimeout(600)
    await page.goto(`${base}/playground`)
    await page.locator('.cm-line', { hasText: 'ADD 10' }).waitFor()
    await page.context().close()
  })

  test('accounts can be added, used and removed', async () => {
    const page = await playground('vault')
    await page.locator('section', { has: page.getByRole('heading', { name: 'Accounts' }) }).getByRole('button', { name: 'Add' }).click()
    await page.getByLabel('Argument 1', { exact: true }).fill('@carol')
    await run(page)
    await status(page, 'Committed')
    assert.match(await row(page, 'carol'), /100.*350/s)
    await page.getByRole('button', { name: 'Remove carol' }).click()
    await run(page)
    await page.getByText('there is no account named `carol`').waitFor()
    await page.context().close()
  })

  test('the lab checks signatures as things change', async () => {
    const page = await open('/playground/lab')
    for (const name of ['Ed25519', 'ML-DSA-44']) {
      const column = page.getByRole('region', { name })
      await column.getByRole('button', { name: 'Sign the message' }).click()
      await column.getByText('Valid signature').waitFor()
      await column.locator('canvas').click({ position: { x: 5, y: 5 } })
      await column.getByText('Not valid: 1 byte of the signature changed').waitFor()
      await column.getByRole('button', { name: 'Undo the damage' }).click()
      await column.getByText('Valid signature').waitFor()
    }
    await page.getByLabel('Amount').fill('9000')
    assert.equal(await page.getByText('Not valid: the message changed after signing').count(), 2)
    await page.getByLabel('Amount').fill('250')
    assert.equal(await page.getByText('Valid signature', { exact: true }).count(), 2)
    await page.getByRole('region', { name: 'Ed25519' }).getByRole('button', { name: 'Generate a new key' }).click()
    await page.getByText('Not valid: this is a different key').waitFor()
    await page.context().close()
  })

  test('the home page runs a real contract', async () => {
    const page = await open('/')
    await page.getByText('Committed. Bob was paid.').waitFor()
    await page.getByRole('button', { name: 'Amount changed after signing' }).click()
    await page.getByText('Rejected. Nothing changed.').waitFor()
    await page.getByRole('button', { name: /signature damaged/ }).click()
    await page.getByText('Reverted. Nothing changed.').waitFor()
    await page.context().close()
  })

  test('sections appear on scroll, and are never hidden from people who prefer less motion', async () => {
    const opacities = (page) => page.locator('[data-reveal]').evaluateAll((all) => all.map((el) => getComputedStyle(el).opacity))
    const moving = await open('/')
    assert.ok((await opacities(moving)).includes('0'))
    for (const section of await moving.locator('[data-reveal]').all()) {
      await section.evaluate((el) => el.scrollIntoView({ block: 'center', behavior: 'instant' }))
      await until(() => section.evaluate((el) => el.hasAttribute('data-seen')), 'a section on screen was not revealed')
    }
    await until(async () => (await opacities(moving)).every((o) => o === '1'), 'a section stayed hidden after scrolling to it')
    await moving.context().close()

    const still = await open('/', undefined, { reducedMotion: 'reduce' })
    assert.ok((await opacities(still)).every((o) => o === '1'))
    assert.equal(await still.evaluate(() => document.getAnimations().length), 0)
    await still.context().close()
  })

  test('the guided run: what Alice signed is paid once, and nothing else is', async () => {
    const page = await open('/playground/guided', undefined, { reducedMotion: 'reduce' })
    const real = () => page.locator('.ledger tbody td:nth-child(2)').allInnerTexts()
    const verdict = page.locator('.verdict-line')
    const send = async (change, expected, why, balances) => {
      if (change) await page.getByRole('radio', { name: change }).check()
      await page.getByRole('button', { name: /^Send/ }).click()
      await verdict.getByText(expected).waitFor()
      await verdict.getByText(why).waitFor()
      assert.deepEqual(await real(), balances, `${change}: ${expected}`)
    }
    const start = ['2,000', '100', '0']
    await page.getByRole('button', { name: 'Sign as Alice' }).waitFor()
    assert.deepEqual(await real(), start)
    assert.ok(await page.getByRole('button', { name: 'Send it' }).isDisabled())
    await page.getByRole('button', { name: 'Sign as Alice' }).click()

    await send('The amount', 'Refused, and undone', 'Alice signed 250 to Bob. What arrived says 900 to Bob.', start)
    assert.deepEqual(await page.locator('.copy b').allInnerTexts(), ['1,100', '1,000', '0'], 'the payment that was undone is still shown')
    await page.getByLabel('New amount').fill('5000')
    await send(null, 'Refused, and undone', 'The vault holds 2,000, which is not enough to pay 5,000.', start)
    await page.getByLabel('New amount').fill('lots')
    assert.ok(await page.getByRole('button', { name: /^Send/ }).isDisabled())
    await send('Who gets paid', 'Refused, and undone', 'What arrived says 250 to Mallory.', start)
    await send('Alice’s signature', 'Refused, and undone', '1 byte of Alice’s signature changed', start)
    await send('Bob’s signature', 'Refused at the door', 'the contract was never started', start)
    await page.getByText('No instructions ran.').waitFor()

    const paid = ['1,750', '350', '0']
    await send('Nothing.', 'Accepted. 250 to Bob.', 'The copy became the real state.', paid)
    await send(null, 'Refused, and undone', 'This approval was already used.', paid)
    await page.getByRole('button', { name: 'Sign again' }).click()
    await page.locator('.signature canvas').click({ position: { x: 200, y: 50 } })
    await send(null, 'Refused, and undone', '1 byte of Alice’s signature changed', paid)
    await page.locator('.signature canvas').click({ position: { x: 200, y: 50 } })
    await send(null, 'Accepted. 250 to Bob.', 'The copy became the real state.', ['1,500', '600', '0'])

    await page.getByRole('button', { name: 'Start over' }).click()
    assert.deepEqual(await real(), start)
    await page.getByRole('link', { name: 'Read the contract' }).click()
    await run(page)
    await status(page, 'Committed')
    await page.context().close()
  })

  test('the guided run shows its working at full speed on a phone', async () => {
    const page = await open('/playground/guided', { width: 390, height: 844 })
    await page.getByRole('button', { name: 'Sign as Alice' }).click()
    await page.getByRole('button', { name: 'Send it' }).click()
    for (const text of ['Checking who sent it', 'Paying, on a copy', 'Checking what Alice signed', 'Accepted. 250 to Bob.']) await page.locator('.verdict-line').getByText(text).waitFor()
    const box = await page.locator('.verdict-line').boundingBox()
    assert.ok(box.y >= 0 && box.y < 844, 'the result is on screen')
    // Leaving halfway through must not break anything.
    await page.getByRole('button', { name: 'Send again' }).click()
    await page.getByRole('link', { name: 'Lab', exact: true }).click()
    await page.getByRole('heading', { name: 'Cryptography lab' }).waitFor()
    await page.waitForTimeout(3000)
    await page.context().close()
  })

  test('moving between pages starts each one at the top, and quick clicks are fine', async () => {
    const page = await open('/')
    await page.getByRole('heading', { name: 'The virtual machine for a post' }).waitFor()
    assert.equal(await page.getByText('Coming soon').count(), 0)
    await page.locator('footer').scrollIntoViewIfNeeded()
    await page.locator('footer').getByRole('link', { name: 'Language' }).click()
    await page.locator('.prose h1', { hasText: 'Language' }).waitFor()
    await until(() => page.evaluate(() => scrollY === 0), 'the next page did not start at the top')
    const nav = page.getByRole('navigation', { name: 'Main' })
    await page.evaluate(() => { for (const href of ['/benchmarks', '/playground', '/docs']) document.querySelector(`#site-nav a[href="${href}"]`).click() })
    await page.locator('.prose h1', { hasText: 'Getting started' }).waitFor()
    await nav.getByRole('link', { name: 'Benchmarks' }).click()
    await page.getByRole('button', { name: 'Measure on this device' }).waitFor()
    await page.goBack()
    await page.locator('.prose h1', { hasText: 'Getting started' }).waitFor()
    await page.context().close()
  })

  test('the header and footer link to the project elsewhere', async () => {
    const page = await open('/')
    for (const area of ['header', 'footer']) {
      for (const [name, href] of [['GitHub', 'https://github.com/qvmdev/qvm'], ['X', 'https://x.com/qvmdev']]) {
        assert.equal(await page.locator(area).getByRole('link', { name: `QVM on ${name}`, exact: true }).getAttribute('href'), href)
      }
    }
    assert.equal((await page.request.get(await page.locator('meta[property="og:image"]').getAttribute('content').then((u) => base + new URL(u).pathname))).headers()['content-type'], 'image/png')
    await page.context().close()
  })

  test('every documentation page opens and every link in it works', async () => {
    const page = await open('/docs')
    await page.locator('.docs-nav a').first().waitFor()
    const slugs = await page.locator('.docs-nav a').evaluateAll((all) => all.map((a) => a.getAttribute('href')))
    assert.equal(slugs.length, 11)
    const links = new Set()
    for (const slug of slugs) {
      await page.goto(base + slug)
      await page.locator('.prose h1').waitFor()
      for (const href of await page.locator('.prose a').evaluateAll((all) => all.map((a) => a.getAttribute('href')))) links.add(href)
    }
    for (const href of links) {
      if (href.startsWith('https://github.com/qvmdev/qvm')) continue
      assert.ok(href.startsWith('/'), href)
      await page.goto(base + href)
      assert.equal(await page.getByText('There is nothing here.').count(), 0, href)
      if (href.startsWith('/docs')) assert.ok(slugs.includes(href.split('#')[0]), href)
    }
    await page.goto(`${base}/nowhere`)
    await page.getByText('There is nothing here.').waitFor()
    await page.context().close()
  })

  test('nothing scrolls sideways at phone, tablet or desktop width', async () => {
    for (const width of [360, 900, 1440]) {
      const page = await open('/', { width, height: 850 })
      for (const path of ['/', '/playground/guided', '/playground', '/playground/lab', '/benchmarks', '/docs/instructions']) {
        await page.goto(base + path)
        await page.locator('h1').first().waitFor({ state: 'attached' })
        await page.waitForTimeout(300)
        assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), `${path} at ${width}`)
      }
      await page.context().close()
    }
  })

  test('a phone can run a contract', async () => {
    const page = await playground('vault', { width: 390, height: 844 })
    await run(page)
    await status(page, 'Committed')
    await page.getByRole('tab', { name: 'Output' }).click()
    await page.getByText('Committed. 1 event').waitFor()
    await page.getByRole('tab', { name: 'Machine' }).click()
    assert.match(await row(page, 'bob'), /350/)
    await page.context().close()
  })
})

// On its own, so that nothing else competes for the processor.
test('benchmarks start empty and are measured', async () => {
  const page = await open('/benchmarks')
  assert.equal(await page.locator('.sample').count(), 0)
  assert.equal(await page.evaluate(() => crossOriginIsolated), true)
  await page.getByRole('button', { name: 'Measure on this device' }).click()
  await page.getByRole('button', { name: 'Download the raw numbers' }).waitFor({ timeout: 60_000 })
  assert.equal(await page.locator('.sample').count(), 8 * 40)
  const [download] = await Promise.all([page.waitForEvent('download'), page.getByRole('button', { name: 'Download the raw numbers' }).click()])
  const { results } = JSON.parse(readFileSync(await download.path(), 'utf8'))
  assert.equal(results.length, 9)
  assert.ok(results.every((r) => r.median > 0 && r.samples.length === 40))
  await page.context().close()
})

test('the browser reported no errors', () => assert.deepEqual(problems, []))
