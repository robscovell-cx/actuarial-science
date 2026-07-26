import { glossary } from '../content/glossary.js'
import { infoIcon } from './tooltips.js'
import { formatCurrency } from '../util.js'

const TERM_BY_TYPE = { QuotaShare: 'quotaShare', RiskXOL: 'riskXOL', AggregateXOL: 'aggregateXOL' }
const LABEL_BY_TYPE = { QuotaShare: 'Quota Share', RiskXOL: 'Risk XOL', AggregateXOL: 'Aggregate XOL' }

let nextId = 1

function defaultLayer(type) {
  const id = `L${nextId++}`
  if (type === 'QuotaShare') return { id, type, share: 0.2 }
  return { id, type, attachment: 1_000_000, limit: 4_000_000 }
}

function moneyInput(key, value) {
  return `<label class="money-input-label">${key === 'attachment' ? 'Attachment' : 'Limit'}
    <input type="text" inputmode="numeric" class="money-input" data-field="${key}" value="${Math.round(value).toLocaleString('en-GB')}" />
  </label>`
}

function renderCard(layer, index, total) {
  const term = TERM_BY_TYPE[layer.type]
  let body = ''
  if (layer.type === 'QuotaShare') {
    body = `
      <div class="slider-row">
        <div class="slider-row-label"><span>Share ceded</span><span class="mono slider-value">${Math.round(layer.share * 100)}%</span></div>
        <input type="range" min="0.01" max="1" step="0.01" value="${layer.share}" data-field="share" />
      </div>`
  } else {
    body = `<div class="money-row">${moneyInput('attachment', layer.attachment)}${moneyInput('limit', layer.limit)}</div>`
  }

  return `
    <div class="card layer-card" data-index="${index}" data-id="${layer.id}">
      <div class="layer-card-head">
        <span class="card-number">0${index + 1}</span>
        <span class="layer-type-badge">${LABEL_BY_TYPE[layer.type]}</span>
        ${infoIcon(term)}
        <span class="layer-card-actions">
          <button type="button" data-action="up" ${index === 0 ? 'disabled' : ''} aria-label="Move layer up">&#9650;</button>
          <button type="button" data-action="down" ${index === total - 1 ? 'disabled' : ''} aria-label="Move layer down">&#9660;</button>
          <button type="button" data-action="delete" aria-label="Remove layer">&times;</button>
        </span>
      </div>
      <p class="placeholder-note">${glossary[term].short}</p>
      ${body}
    </div>`
}

/** Renders the ordered layer-chain builder into `container`. Every change
 * (param edit, reorder, add, delete) calls `onChange(newLayersArray)` —
 * no new RNG draws are needed for any of these, so main.js can recompute
 * the chain instantly over cached claims. */
export function createLayerBuilder(container, layers, onChange) {
  function render() {
    container.innerHTML = `
      ${layers.map((l, i) => renderCard(l, i, layers.length)).join('')}
      <div class="card add-layer-card">
        <select id="add-layer-type">
          <option value="QuotaShare">Quota Share</option>
          <option value="RiskXOL">Risk XOL</option>
          <option value="AggregateXOL">Aggregate XOL</option>
        </select>
        <button type="button" id="add-layer-btn" class="btn-gold-ghost">+ Add Layer</button>
      </div>
    `
  }

  render()

  function emit() {
    onChange(layers)
  }

  container.addEventListener('input', (e) => {
    const card = e.target.closest('.layer-card')
    if (!card) return
    const idx = Number(card.dataset.index)
    const field = e.target.dataset.field
    if (!field) return
    if (field === 'share') {
      layers[idx].share = parseFloat(e.target.value)
      card.querySelector('.slider-value').textContent = `${Math.round(layers[idx].share * 100)}%`
      emit()
    } else if (field === 'attachment' || field === 'limit') {
      const raw = Number(e.target.value.replace(/[^0-9.]/g, ''))
      layers[idx][field] = Number.isFinite(raw) ? raw : 0
      emit()
    }
  })

  container.addEventListener('change', (e) => {
    const card = e.target.closest('.layer-card')
    if (card && (e.target.dataset.field === 'attachment' || e.target.dataset.field === 'limit')) {
      e.target.value = formatCurrency(layers[Number(card.dataset.index)][e.target.dataset.field]).replace('£', '')
    }
  })

  container.addEventListener('click', (e) => {
    const card = e.target.closest('.layer-card')
    if (card) {
      const idx = Number(card.dataset.index)
      const action = e.target.dataset.action
      if (action === 'delete') {
        layers.splice(idx, 1)
        render()
        emit()
      } else if (action === 'up' && idx > 0) {
        ;[layers[idx - 1], layers[idx]] = [layers[idx], layers[idx - 1]]
        render()
        emit()
      } else if (action === 'down' && idx < layers.length - 1) {
        ;[layers[idx], layers[idx + 1]] = [layers[idx + 1], layers[idx]]
        render()
        emit()
      }
      return
    }
    if (e.target.id === 'add-layer-btn') {
      const type = container.querySelector('#add-layer-type').value
      layers.push(defaultLayer(type))
      render()
      emit()
    }
  })

  return {
    setLayers(newLayers) {
      layers = newLayers
      render()
    },
  }
}
