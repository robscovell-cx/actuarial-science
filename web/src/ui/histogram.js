const BIN_COUNT = 28
const PAD = { top: 28, right: 12, bottom: 28, left: 12 }

function niceCurrency(v) {
  if (v >= 1_000_000) return `£${(v / 1_000_000).toFixed(v % 1_000_000 === 0 ? 0 : 1)}M`
  if (v >= 1_000) return `£${Math.round(v / 1_000)}k`
  return `£${Math.round(v)}`
}

function maxOf(arr) {
  let m = 0
  for (let i = 0; i < arr.length; i++) if (arr[i] > m) m = arr[i]
  return m
}

function histogramCounts(values, binCount, maxVal) {
  const counts = new Array(binCount).fill(0)
  if (maxVal <= 0) return counts
  const binWidth = maxVal / binCount
  for (let i = 0; i < values.length; i++) {
    const idx = Math.min(binCount - 1, Math.floor(values[i] / binWidth))
    counts[idx]++
  }
  return counts
}

function roundRectTop(ctx, x, y, w, h, r) {
  const rr = Math.min(r, w / 2, h)
  ctx.beginPath()
  ctx.moveTo(x, y + h)
  ctx.lineTo(x, y + rr)
  ctx.arcTo(x, y, x + rr, y, rr)
  ctx.lineTo(x + w - rr, y)
  ctx.arcTo(x + w, y, x + w, y + rr, rr)
  ctx.lineTo(x + w, y + h)
  ctx.closePath()
}

/** Paired gross-vs-net loss histogram on a shared bin range. Net is a solid
 * filled bar (--chart-net); gross is a hollow outline silhouette in --muted
 * behind it — distinguished by shape as well as color (dataviz-skill
 * secondary-encoding requirement), so gray reading low-chroma is fine here. */
export function createHistogram(canvas) {
  const ctx = canvas.getContext('2d')
  const style = getComputedStyle(document.documentElement)
  const netColor = style.getPropertyValue('--chart-net').trim() || '#2f6fb0'
  const mutedColor = style.getPropertyValue('--muted').trim() || '#6b7080'
  const goldColor = style.getPropertyValue('--gold').trim() || '#b8973a'
  const inkMid = style.getPropertyValue('--ink-mid').trim() || '#2a2d38'

  function resize() {
    const dpr = window.devicePixelRatio || 1
    const rect = canvas.getBoundingClientRect()
    canvas.width = Math.max(1, Math.round(rect.width * dpr))
    canvas.height = Math.max(1, Math.round(rect.height * dpr))
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0)
    return { w: rect.width, h: rect.height }
  }

  function update(grossPerIter, netPerIter, stats) {
    const { w, h } = resize()
    ctx.clearRect(0, 0, w, h)
    if (w === 0 || h === 0) return

    const maxVal = Math.max(maxOf(grossPerIter), maxOf(netPerIter)) * 1.02
    const grossCounts = histogramCounts(grossPerIter, BIN_COUNT, maxVal)
    const netCounts = histogramCounts(netPerIter, BIN_COUNT, maxVal)
    const maxCount = Math.max(maxOf(grossCounts), maxOf(netCounts)) || 1

    const plotW = w - PAD.left - PAD.right
    const plotH = h - PAD.top - PAD.bottom
    const binW = plotW / BIN_COUNT
    const gap = Math.min(2, binW * 0.08)

    // Legend
    ctx.font = '11px var(--sans, sans-serif)'
    ctx.textBaseline = 'middle'
    ctx.fillStyle = mutedColor
    ctx.strokeStyle = mutedColor
    ctx.lineWidth = 1.5
    ctx.strokeRect(PAD.left, 6, 10, 10)
    ctx.fillText('Gross', PAD.left + 16, 11)
    ctx.fillStyle = netColor
    ctx.fillRect(PAD.left + 66, 6, 10, 10)
    ctx.fillStyle = mutedColor
    ctx.fillText('Net', PAD.left + 82, 11)

    // Net bars (filled)
    ctx.fillStyle = netColor
    for (let i = 0; i < BIN_COUNT; i++) {
      const barH = (netCounts[i] / maxCount) * plotH
      if (barH <= 0) continue
      const x = PAD.left + i * binW + gap / 2
      const y = PAD.top + plotH - barH
      roundRectTop(ctx, x, y, binW - gap, barH, 3)
      ctx.fill()
    }

    // Gross outline silhouette
    ctx.strokeStyle = mutedColor
    ctx.lineWidth = 1.5
    ctx.beginPath()
    for (let i = 0; i < BIN_COUNT; i++) {
      const barH = (grossCounts[i] / maxCount) * plotH
      const x0 = PAD.left + i * binW
      const x1 = x0 + binW
      const y = PAD.top + plotH - barH
      ctx.moveTo(x0, PAD.top + plotH)
      ctx.lineTo(x0, y)
      ctx.lineTo(x1, y)
    }
    ctx.lineTo(PAD.left + plotW, PAD.top + plotH)
    ctx.stroke()

    // Baseline
    ctx.strokeStyle = mutedColor
    ctx.globalAlpha = 0.4
    ctx.lineWidth = 1
    ctx.beginPath()
    ctx.moveTo(PAD.left, PAD.top + plotH + 0.5)
    ctx.lineTo(PAD.left + plotW, PAD.top + plotH + 0.5)
    ctx.stroke()
    ctx.globalAlpha = 1

    // VaR / TVaR markers on the net distribution — stagger the labels
    // vertically when the two lines sit close together so they don't overlap.
    if (stats) {
      const xVar = PAD.left + (stats.varAlpha / maxVal) * plotW
      const xTvar = PAD.left + (stats.tvarAlpha / maxVal) * plotW
      const collide = Math.abs(xVar - xTvar) < 34
      drawMarker(ctx, stats.varAlpha, maxVal, PAD, plotW, plotH, goldColor, 'VaR', collide ? 0 : 0)
      drawMarker(ctx, stats.tvarAlpha, maxVal, PAD, plotW, plotH, goldColor, 'TVaR', collide ? 11 : 0)
    }

    // X-axis ticks
    ctx.fillStyle = mutedColor
    ctx.font = '10px var(--mono, monospace)'
    ctx.textAlign = 'center'
    const tickCount = 4
    for (let i = 0; i <= tickCount; i++) {
      const v = (maxVal * i) / tickCount
      const x = PAD.left + (v / maxVal) * plotW
      ctx.fillText(niceCurrency(v), x, h - 8)
    }
    ctx.textAlign = 'left'
    void inkMid
  }

  return { update }
}

function drawMarker(ctx, value, maxVal, pad, plotW, plotH, color, label, extraLabelOffset) {
  if (!(value > 0) || value > maxVal) return
  const x = pad.left + (value / maxVal) * plotW
  ctx.strokeStyle = color
  ctx.lineWidth = 2
  ctx.beginPath()
  ctx.moveTo(x, pad.top)
  ctx.lineTo(x, pad.top + plotH)
  ctx.stroke()
  ctx.fillStyle = color
  ctx.font = 'bold 10px var(--mono, monospace)'
  ctx.textAlign = 'center'
  ctx.fillText(label, x, pad.top - 4 + extraLabelOffset)
  ctx.textAlign = 'left'
}
