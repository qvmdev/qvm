import { useEffect, useRef, useState } from 'react'

/** Every byte is one square, darker for higher values. Selecting one flips its lowest bit. */
export function Bytes({ data, original, onFlip, label, cell = data.length > 500 ? 10 : 18 }: { data: Uint8Array; original: Uint8Array; onFlip: (i: number) => void; label: string; cell?: number }) {
  const ref = useRef<HTMLCanvasElement>(null)
  const [at, setAt] = useState(0)
  const [width, setWidth] = useState(0)
  const columns = Math.max(1, Math.floor(width / cell))
  const rows = Math.ceil(data.length / columns)
  useEffect(() => {
    const observer = new ResizeObserver(([e]) => setWidth(Math.floor(e.contentRect.width)))
    if (ref.current?.parentElement) observer.observe(ref.current.parentElement)
    return () => observer.disconnect()
  }, [])
  useEffect(() => {
    const canvas = ref.current
    const ctx = canvas?.getContext('2d')
    if (!canvas || !ctx || !width) return
    const ratio = Math.min(2, devicePixelRatio)
    canvas.width = columns * cell * ratio
    canvas.height = rows * cell * ratio
    ctx.scale(ratio, ratio)
    const style = getComputedStyle(canvas)
    const [ink, bad] = [style.color, style.getPropertyValue('--bad')]
    data.forEach((byte, i) => {
      const changed = byte !== original[i]
      const size = changed ? cell - 1 : 1.5 + (byte / 255) * (cell - 3.5)
      const [x, y] = [(i % columns) * cell, Math.floor(i / columns) * cell]
      ctx.fillStyle = changed ? bad : ink
      ctx.fillRect(x + (cell - size) / 2, y + (cell - size) / 2, size, size)
      if (i === at && document.activeElement === canvas) { ctx.strokeStyle = ink; ctx.strokeRect(x + 0.5, y + 0.5, cell - 1, cell - 1) }
    })
  }, [data, original, width, columns, rows, cell, at])
  const move = (by: number) => setAt((i) => Math.min(data.length - 1, Math.max(0, i + by)))
  return (
    <div>
      <canvas ref={ref} className="bytes" style={{ width: columns * cell, height: rows * cell }} tabIndex={0} role="application"
        aria-label={`${label}. Arrow keys move between bytes, Enter flips a bit. Byte ${at + 1} of ${data.length} is ${data[at]}.`}
        onFocus={() => setAt((i) => i)}
        onPointerDown={(e) => {
          const box = e.currentTarget.getBoundingClientRect()
          const i = Math.floor((e.clientY - box.top) / cell) * columns + Math.floor((e.clientX - box.left) / cell)
          if (i >= 0 && i < data.length) { setAt(i); onFlip(i) }
        }}
        onKeyDown={(e) => {
          const by = { ArrowLeft: -1, ArrowRight: 1, ArrowUp: -columns, ArrowDown: columns }[e.key]
          if (by) { e.preventDefault(); move(by) }
          if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); onFlip(at) }
        }} />
    </div>
  )
}
