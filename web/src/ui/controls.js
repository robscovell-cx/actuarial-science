import { presets } from '../content/presets.js'
import { infoIcon } from './tooltips.js'

const FREQ_PARAMS = {
  poisson: [{ key: 'lambda', label: 'λ — claims per year', min: 0.1, max: 20, step: 0.1 }],
  negative_binomial: [
    { key: 'r', label: 'r — dispersion', min: 0.5, max: 20, step: 0.5 },
    { key: 'p', label: 'p — success prob.', min: 0.05, max: 0.95, step: 0.01 },
  ],
}

const SEV_PARAMS = {
  lognormal: [
    { key: 'mu', label: 'μ — log-mean', min: 6, max: 14, step: 0.1 },
    { key: 'sigma', label: 'σ — log-spread', min: 0.2, max: 2.5, step: 0.05 },
  ],
  pareto: [
    { key: 'scale', label: 'scale', min: 10_000, max: 2_000_000, step: 10_000 },
    { key: 'shape', label: 'shape (α)', min: 1.1, max: 5, step: 0.1 },
  ],
  weibull: [
    { key: 'scale', label: 'scale', min: 10_000, max: 2_000_000, step: 10_000 },
    { key: 'shape', label: 'shape (k)', min: 0.5, max: 4, step: 0.1 },
  ],
}

const FREQ_TERM = { poisson: 'poisson', negative_binomial: 'negative_binomial' }
const SEV_TERM = { lognormal: 'lognormal', pareto: 'pareto', weibull: 'weibull' }

function sliderRow(spec, value) {
  return `
    <div class="slider-row" data-param="${spec.key}">
      <div class="slider-row-label">
        <span>${spec.label}</span>
        <span class="mono slider-value">${formatParamValue(value)}</span>
      </div>
      <input type="range" min="${spec.min}" max="${spec.max}" step="${spec.step}" value="${value}" data-param="${spec.key}" />
    </div>`
}

function formatParamValue(v) {
  return v >= 1000 ? Math.round(v).toLocaleString('en-GB') : v
}

function renderDistBlock(kind, distType, params, values) {
  const specs = params[distType]
  const options = Object.keys(params)
    .map((t) => `<option value="${t}" ${t === distType ? 'selected' : ''}>${labelFor(t)}</option>`)
    .join('')
  const termMap = kind === 'frequency' ? FREQ_TERM : SEV_TERM
  return `
    <div class="dist-block" data-kind="${kind}">
      <div class="dist-select-row">
        <select data-role="dist-type">${options}</select>
        ${infoIcon(termMap[distType])}
      </div>
      <div class="dist-params">
        ${specs.map((s) => sliderRow(s, values[s.key])).join('')}
      </div>
    </div>`
}

function labelFor(type) {
  return (
    {
      poisson: 'Poisson',
      negative_binomial: 'Negative Binomial',
      lognormal: 'Lognormal',
      pareto: 'Pareto',
      weibull: 'Weibull',
    }[type] || type
  )
}

function defaultParams(kind, distType) {
  const specs = (kind === 'frequency' ? FREQ_PARAMS : SEV_PARAMS)[distType]
  const out = { type: distType }
  for (const s of specs) out[s.key] = (s.min + s.max) / 4
  return out
}

/**
 * Renders the frequency/severity control blocks + precision/seed/preset
 * controls into `container`. Distribution-param sliders update instantly
 * (debounced resample happens in main.js); distribution-type changes and
 * preset selection fully re-render this component.
 */
function matchingPresetIndex(state) {
  const key = JSON.stringify({ frequency: state.frequency, severity: state.severity, layers: state.layers })
  return presets.findIndex((p) => JSON.stringify({ frequency: p.frequency, severity: p.severity, layers: p.layers }) === key)
}

export function createControls(container, state, handlers) {
  function render() {
    const matchIdx = matchingPresetIndex(state)
    container.innerHTML = `
      <div class="control-group">
        <label class="control-label" for="preset-select">Preset</label>
        <select id="preset-select">
          <option value="" ${matchIdx === -1 ? 'selected' : ''}>— Custom —</option>
          ${presets.map((p, i) => `<option value="${i}" ${i === matchIdx ? 'selected' : ''}>${p.name}</option>`).join('')}
        </select>
      </div>

      <h2 class="section-title" style="margin-top:1.25rem">Frequency ${infoIcon('frequency')}</h2>
      ${renderDistBlock('frequency', state.frequency.type, FREQ_PARAMS, state.frequency)}

      <h2 class="section-title" style="margin-top:1.25rem">Severity ${infoIcon('severity')}</h2>
      ${renderDistBlock('severity', state.severity.type, SEV_PARAMS, state.severity)}

      <h2 class="section-title" style="margin-top:1.25rem">Precision &amp; Seed ${infoIcon('monteCarlo')}</h2>
      <div class="control-group">
        <label class="control-label" for="iterations-select">Simulated years</label>
        <select id="iterations-select">
          <option value="5000" ${state.iterations === 5000 ? 'selected' : ''}>5,000 (fast)</option>
          <option value="20000" ${state.iterations === 20000 ? 'selected' : ''}>20,000</option>
          <option value="100000" ${state.iterations === 100000 ? 'selected' : ''}>100,000 (slower)</option>
        </select>
      </div>
      <button type="button" id="reshuffle-btn" class="btn-gold">↻ Reshuffle</button>
    `
  }

  render()

  container.addEventListener('input', (e) => {
    const row = e.target.closest('.slider-row')
    if (!row) return
    const block = e.target.closest('.dist-block')
    const kind = block.dataset.kind
    const key = row.dataset.param
    const value = parseFloat(e.target.value)
    row.querySelector('.slider-value').textContent = formatParamValue(value)
    const current = kind === 'frequency' ? state.frequency : state.severity
    const updated = { ...current, [key]: value }
    if (kind === 'frequency') handlers.onFrequencyChange(updated)
    else handlers.onSeverityChange(updated)
  })

  container.addEventListener('change', (e) => {
    if (e.target.id === 'preset-select') {
      const idx = e.target.value
      if (idx === '') return
      handlers.onPresetSelect(presets[Number(idx)])
      return
    }
    if (e.target.id === 'iterations-select') {
      handlers.onIterationsChange(Number(e.target.value))
      return
    }
    if (e.target.dataset.role === 'dist-type') {
      const block = e.target.closest('.dist-block')
      const kind = block.dataset.kind
      const updated = defaultParams(kind, e.target.value)
      if (kind === 'frequency') handlers.onFrequencyChange(updated)
      else handlers.onSeverityChange(updated)
    }
  })

  container.addEventListener('click', (e) => {
    if (e.target.id === 'reshuffle-btn') handlers.onReshuffle()
  })

  return {
    setState(newState) {
      state = newState
      render()
    },
  }
}
