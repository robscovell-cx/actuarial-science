const FALL_DURATION_MS = 4200
const SPAWN_INTERVAL_MS = 260
const MIN_R = 3
const MAX_R = 20
const FLASH_DURATION_MS = 450

const TYPE_LABEL = { QuotaShare: 'Quota Share', RiskXOL: 'Risk XOL', AggregateXOL: 'Aggregate XOL' }

function layerLabel(layer) {
  if (layer.type === 'QuotaShare') return `${TYPE_LABEL[layer.type]} — ${Math.round(layer.share * 100)}%`
  const fmt = (v) => (v >= 1_000_000 ? `${(v / 1_000_000).toFixed(1)}M` : `${Math.round(v / 1000)}k`)
  return `${TYPE_LABEL[layer.type]} — ${fmt(layer.limit)} xs ${fmt(layer.attachment)}`
}

function lerp(a, b, t) {
  return a + (b - a) * t
}

function colorForValue(t, netColor, goldColor) {
  // t in [0,1]: small claims read as a pale, cool tint; large claims warm to gold.
  const pale = [226, 228, 234]
  const gold = hexToRgb(goldColor) || [184, 151, 58]
  const net = hexToRgb(netColor) || [47, 111, 176]
  const base = t < 0.5 ? lerpRgb(pale, net, t * 2) : lerpRgb(net, gold, (t - 0.5) * 2)
  return `rgb(${base[0]}, ${base[1]}, ${base[2]})`
}

function lerpRgb(a, b, t) {
  return [lerp(a[0], b[0], t), lerp(a[1], b[1], t), lerp(a[2], b[2], t)]
}

function hexToRgb(hex) {
  const m = /^#?([a-f\d]{2})([a-f\d]{2})([a-f\d]{2})$/i.exec(hex)
  return m ? [parseInt(m[1], 16), parseInt(m[2], 16), parseInt(m[3], 16)] : null
}

/**
 * Claims spawn at the top of the stage and fall through translucent bands —
 * one per reinsurance layer — shrinking and flashing gold at each band that
 * partially cedes them, so cession is visible rather than abstract. This is
 * the highest design-effort piece of the lab per the plan.
 */
export function createRainAnimation(canvas, captionEl) {
  const ctx = canvas.getContext('2d')
  const style = getComputedStyle(document.documentElement)
  const netColor = style.getPropertyValue('--chart-net').trim() || '#2f6fb0'
  const goldColor = style.getPropertyValue('--gold').trim() || '#b8973a'

  let sample = []
  let layers = []
  let maxGross = 1
  let drops = []
  let flashes = []
  let lastSpawn = 0
  let sampleCursor = 0
  let rafHandle = null

  function resize() {
    const dpr = window.devicePixelRatio || 1
    const rect = canvas.getBoundingClientRect()
    canvas.width = Math.max(1, Math.round(rect.width * dpr))
    canvas.height = Math.max(1, Math.round(rect.height * dpr))
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0)
    return { w: rect.width, h: rect.height }
  }

  function precomputeSizes(claim) {
    const sizes = [claim.gross]
    let running = claim.gross
    for (let i = 0; i < claim.perLayerRecovery.length; i++) {
      running -= claim.perLayerRecovery[i]
      sizes.push(running)
    }
    return sizes
  }

  function spawnDrop(w) {
    if (sample.length === 0) return
    const claim = sample[sampleCursor % sample.length]
    sampleCursor++
    drops.push({
      sizes: precomputeSizes(claim),
      x: 16 + Math.random() * (w - 32),
      born: performance.now(),
      lastZone: -1,
    })
  }

  function radiusFor(value) {
    const t = Math.max(0, Math.min(1, value / maxGross))
    return MIN_R + (MAX_R - MIN_R) * Math.sqrt(t)
  }

  function colorFor(value) {
    const t = Math.max(0, Math.min(1, value / maxGross))
    return colorForValue(t, netColor, goldColor)
  }

  function drawBands(w, h, zoneCount) {
    ctx.font = '10px var(--sans, sans-serif)'
    ctx.textAlign = 'left'
    for (let i = 0; i < zoneCount; i++) {
      const yTop = (h / zoneCount) * i
      if (i % 2 === 1) {
        ctx.fillStyle = 'rgba(255,255,255,0.03)'
        ctx.fillRect(0, yTop, w, h / zoneCount)
      }
      if (i > 0) {
        const boundaryY = yTop
        ctx.strokeStyle = 'rgba(255,255,255,0.12)'
        ctx.lineWidth = 1
        ctx.beginPath()
        ctx.moveTo(0, boundaryY + 0.5)
        ctx.lineTo(w, boundaryY + 0.5)
        ctx.stroke()
        ctx.fillStyle = 'rgba(255,255,255,0.55)'
        ctx.fillText(layerLabel(layers[i - 1]), 10, boundaryY + 13)
      }
    }
  }

  function frame(now) {
    const { w, h } = resize()
    ctx.clearRect(0, 0, w, h)
    if (w === 0 || h === 0) {
      rafHandle = requestAnimationFrame(frame)
      return
    }

    const zoneCount = Math.max(1, layers.length + 1)
    drawBands(w, h, zoneCount)

    if (now - lastSpawn > SPAWN_INTERVAL_MS) {
      spawnDrop(w)
      lastSpawn = now
    }

    const zoneHeight = h / zoneCount
    drops = drops.filter((d) => now - d.born < FALL_DURATION_MS)
    for (const d of drops) {
      const t = (now - d.born) / FALL_DURATION_MS
      const y = t * h
      const zone = Math.min(zoneCount - 1, Math.floor(y / zoneHeight))
      if (zone > d.lastZone) {
        for (let z = d.lastZone + 1; z <= zone; z++) {
          const recovery = z > 0 ? d.sizes[z - 1] - d.sizes[z] : 0
          if (recovery > 0) flashes.push({ x: d.x, y: z * zoneHeight, born: now })
        }
        d.lastZone = zone
      }
      const value = d.sizes[Math.min(zone, d.sizes.length - 1)]
      ctx.fillStyle = colorFor(value)
      ctx.beginPath()
      ctx.arc(d.x, y, radiusFor(value), 0, Math.PI * 2)
      ctx.fill()
    }

    flashes = flashes.filter((f) => now - f.born < FLASH_DURATION_MS)
    for (const f of flashes) {
      const t = (now - f.born) / FLASH_DURATION_MS
      ctx.globalAlpha = 1 - t
      ctx.fillStyle = goldColor
      ctx.beginPath()
      ctx.arc(f.x, f.y, 3 + t * 14, 0, Math.PI * 2)
      ctx.fill()
      ctx.globalAlpha = 1
    }

    rafHandle = requestAnimationFrame(frame)
  }

  function drawStaticSnapshot() {
    const { w, h } = resize()
    ctx.clearRect(0, 0, w, h)
    if (w === 0 || h === 0) return
    const zoneCount = Math.max(1, layers.length + 1)
    drawBands(w, h, zoneCount)
    if (sample.length === 0) return
    const perZone = 4
    for (let z = 0; z < zoneCount; z++) {
      const yCenter = (z + 0.5) * (h / zoneCount)
      for (let i = 0; i < perZone; i++) {
        const claim = sample[(i * 7) % sample.length]
        const value = precomputeSizes(claim)[Math.min(z, claim.perLayerRecovery.length)]
        const x = ((i + 1) / (perZone + 1)) * w
        ctx.fillStyle = colorFor(value)
        ctx.beginPath()
        ctx.arc(x, yCenter, radiusFor(value), 0, Math.PI * 2)
        ctx.fill()
      }
    }
  }

  function start() {
    const prefersReduced = window.matchMedia('(prefers-reduced-motion: reduce)').matches
    if (rafHandle) cancelAnimationFrame(rafHandle)
    if (prefersReduced) {
      drawStaticSnapshot()
      if (captionEl) captionEl.textContent = 'Animation paused (reduced motion) — showing claim sizes at each stage.'
      return
    }
    if (captionEl) captionEl.textContent = ''
    drops = []
    flashes = []
    sampleCursor = 0
    lastSpawn = 0
    rafHandle = requestAnimationFrame(frame)
  }

  function update(newSample, newLayers) {
    sample = newSample
    layers = newLayers
    maxGross = sample.reduce((m, c) => Math.max(m, c.gross), 1)
    start()
  }

  window.matchMedia('(prefers-reduced-motion: reduce)').addEventListener('change', () => {
    if (sample.length > 0) start()
  })

  return { update }
}
