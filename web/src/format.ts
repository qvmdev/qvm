/** Shortens a long hex string, keeping both ends. */
export const short = (hex: string, head = 6, tail = 4) => (hex.length > head + tail + 4 ? `${hex.slice(0, head)}…${hex.slice(-tail)}` : hex)
export const count = (n: number) => n.toLocaleString('en-US')
export const micros = (n: number) => {
  const [value, unit] = n >= 1000 ? [n / 1000, 'ms'] : n >= 1 ? [n, 'µs'] : [n * 1000, 'ns']
  return `${value >= 100 ? value.toFixed(0) : value >= 10 ? value.toFixed(1) : value.toFixed(2)} ${unit}`
}
export function download(name: string, text: string) {
  const url = URL.createObjectURL(new Blob([text], { type: 'application/json' }))
  const link = Object.assign(document.createElement('a'), { href: url, download: name })
  link.click()
  setTimeout(() => URL.revokeObjectURL(url), 1000)
}
