import './style/tokens.css'
import './style/base.css'
import './style/layout.css'
import './style/components.css'

import { presets } from './content/presets.js'
import { mulberry32 } from './sim/rng.ts'
import { runBatch, recomputeFromCachedClaims, computeSummaryStats } from './sim/simulate.ts'
import { createControls } from './ui/controls.js'
import { createLayerBuilder } from './ui/layerBuilder.js'
import { createStatsPanel } from './ui/statsPanel.js'
import { createHistogram } from './ui/histogram.js'
import { createConvergenceChart } from './ui/convergenceChart.js'
import { createRainAnimation } from './ui/rainAnimation.js'
import { initTooltips } from './ui/tooltips.js'
import { debounce } from './util.js'

document.querySelector('#app').innerHTML = `
  <header class="site-header">
    <a class="brand" href="#">Layer<em>s</em></a>
    <span class="eyebrow">A Reinsurance Lab</span>
  </header>
  <main class="workspace">
    <section class="panel" id="control-rail">
      <div id="controls-container"></div>
      <h2 class="section-title" style="margin-top:1.5rem">Reinsurance Layers</h2>
      <div id="layer-builder-container"></div>
    </section>
    <section class="panel panel--stage" id="stage">
      <canvas id="rain-canvas"></canvas>
      <p id="rain-caption" class="rain-caption"></p>
    </section>
    <section class="panel" id="results-rail">
      <h2 class="section-title">Summary Stats</h2>
      <div id="stats-panel-container"></div>
      <h2 class="section-title" style="margin-top:1.5rem">Loss Distribution</h2>
      <div class="chart-card">
        <canvas id="histogram-canvas"></canvas>
      </div>
      <h2 class="section-title" style="margin-top:1.5rem">
        Convergence
        <button type="button" id="replay-convergence-btn" class="replay-btn">&#9658; Replay</button>
      </h2>
      <div class="chart-card">
        <canvas id="convergence-canvas"></canvas>
      </div>
    </section>
  </main>
`

initTooltips()

const initialPreset = presets[0]
const state = {
  frequency: { ...initialPreset.frequency },
  severity: { ...initialPreset.severity },
  layers: initialPreset.layers.map((l) => ({ ...l })),
  iterations: 5000,
  seed: 42,
  alpha: 0.95,
}

let batch = null

function currentConfig() {
  return { frequency: state.frequency, severity: state.severity, layers: state.layers }
}

function resample() {
  const rng = mulberry32(state.seed)
  batch = runBatch(currentConfig(), state.iterations, rng)
  render()
}

function recomputeLayersOnly() {
  if (!batch) {
    resample()
    return
  }
  batch = recomputeFromCachedClaims(batch.rawClaimsPerIteration, state.layers)
  render()
}

const debouncedResample = debounce(resample, 200)

function render() {
  if (!batch) return
  const stats = computeSummaryStats(batch, state.alpha)
  statsPanel.update(stats)
  histogram.update(batch.grossPerIter, batch.netPerIter, stats)
  convergenceChart.update(batch.netPerIter)
  rainAnimation.update(batch.animationSampleClaims, state.layers)
}

const controls = createControls(document.querySelector('#controls-container'), state, {
  onFrequencyChange(newFreq) {
    state.frequency = newFreq
    debouncedResample()
  },
  onSeverityChange(newSev) {
    state.severity = newSev
    debouncedResample()
  },
  onIterationsChange(n) {
    state.iterations = n
    resample()
  },
  onReshuffle() {
    state.seed = Math.floor(Math.random() * 2 ** 31)
    resample()
  },
  onPresetSelect(preset) {
    state.frequency = { ...preset.frequency }
    state.severity = { ...preset.severity }
    state.layers = preset.layers.map((l) => ({ ...l }))
    controls.setState(state)
    layerBuilder.setLayers(state.layers)
    resample()
  },
})

const layerBuilder = createLayerBuilder(document.querySelector('#layer-builder-container'), state.layers, (newLayers) => {
  state.layers = newLayers
  recomputeLayersOnly()
})

const statsPanel = createStatsPanel(document.querySelector('#stats-panel-container'))
const histogram = createHistogram(document.querySelector('#histogram-canvas'))
const convergenceChart = createConvergenceChart(document.querySelector('#convergence-canvas'))
const rainAnimation = createRainAnimation(document.querySelector('#rain-canvas'), document.querySelector('#rain-caption'))

document.querySelector('#replay-convergence-btn').addEventListener('click', () => convergenceChart.replay())

resample()
