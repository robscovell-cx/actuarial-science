import { runningMean } from '../sim/stats.ts'

const PAD = { top: 12, right: 12, bottom: 22, left: 12 }
const MAX_POINTS = 400

function downsample(series) {
  const n = series.length
  if (n <= MAX_POINTS) return Array.from(series)
  const out = new Array(MAX_POINTS)
  const stride = (n - 1) / (MAX_POINTS - 1)
  for (let i = 0; i < MAX_POINTS; i++) out[i] = series[Math.round(i * stride)]
  return out
}

/** Running-mean convergence line: as simulated iterations grow, the net-loss
 * average settles down. `replay()` redraws it growing left-to-right over
 * ~1.5s so students can watch the settling happen, not just see a static line. */
export function createConvergenceChart(canvas) {
  const ctx = canvas.getContext('2d')
  const style = getComputedStyle(document.documentElement)
  const netColor = style.getPropertyValue('--chart-net').trim() || '#2f6fb0'
  const mutedColor = style.getPropertyValue('--muted').trim() || '#6b7080'

  let points = []
  let animHandle = null

  function resize() {
    const dpr = window.devicePixelRatio || 1
    const rect = canvas.getBoundingClientRect()
    canvas.width = Math.max(1, Math.round(rect.width * dpr))
    canvas.height = Math.max(1, Math.round(rect.height * dpr))
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0)
    return { w: rect.width, h: rect.height }
  }

  function drawUpTo(fraction) {
    const { w, h } = resize()
    ctx.clearRect(0, 0, w, h)
    if (points.length === 0 || w === 0 || h === 0) return

    const plotW = w - PAD.left - PAD.right
    const plotH = h - PAD.top - PAD.bottom
    const minV = Math.min(...points)
    const maxV = Math.max(...points)
    const span = maxV - minV || 1

    const visibleCount = Math.max(2, Math.round(points.length * fraction))

    // gridline at final mean
    ctx.strokeStyle = mutedColor
    ctx.globalAlpha = 0.35
    ctx.lineWidth = 1
    const finalY = PAD.top + plotH - ((points[points.length - 1] - minV) / span) * plotH
    ctx.beginPath()
    ctx.moveTo(PAD.left, finalY + 0.5)
    ctx.lineTo(PAD.left + plotW, finalY + 0.5)
    ctx.stroke()
    ctx.globalAlpha = 1

    ctx.strokeStyle = netColor
    ctx.lineWidth = 2
    ctx.lineJoin = 'round'
    ctx.lineCap = 'round'
    ctx.beginPath()
    for (let i = 0; i < visibleCount; i++) {
      const x = PAD.left + (i / (points.length - 1)) * plotW
      const y = PAD.top + plotH - ((points[i] - minV) / span) * plotH
      if (i === 0) ctx.moveTo(x, y)
      else ctx.lineTo(x, y)
    }
    ctx.stroke()

    // end marker
    const lastIdx = visibleCount - 1
    const lastX = PAD.left + (lastIdx / (points.length - 1)) * plotW
    const lastY = PAD.top + plotH - ((points[lastIdx] - minV) / span) * plotH
    ctx.fillStyle = netColor
    ctx.beginPath()
    ctx.arc(lastX, lastY, 4, 0, Math.PI * 2)
    ctx.fill()
    ctx.strokeStyle = '#fff'
    ctx.lineWidth = 2
    ctx.stroke()

    ctx.fillStyle = mutedColor
    ctx.font = '10px var(--sans, sans-serif)'
    ctx.textAlign = 'left'
    ctx.fillText('Simulated iterations →', PAD.left, h - 6)
  }

  function update(netPerIter) {
    if (animHandle) cancelAnimationFrame(animHandle)
    points = downsample(runningMean(netPerIter))
    drawUpTo(1)
  }

  function replay() {
    if (points.length === 0) return
    if (animHandle) cancelAnimationFrame(animHandle)
    const prefersReduced = window.matchMedia('(prefers-reduced-motion: reduce)').matches
    if (prefersReduced) {
      drawUpTo(1)
      return
    }
    const duration = 1400
    const start = performance.now()
    function frame(now) {
      const t = Math.min(1, (now - start) / duration)
      drawUpTo(t)
      if (t < 1) animHandle = requestAnimationFrame(frame)
    }
    animHandle = requestAnimationFrame(frame)
  }

  return { update, replay }
}
