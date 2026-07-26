import { infoIcon } from './tooltips.js'
import { formatCurrency, formatPercent } from '../util.js'

const ROWS = [
  { key: 'grossMean', label: 'Gross Mean', term: 'gross' },
  { key: 'netMean', label: 'Net Mean', term: 'net' },
  { key: 'grossStdDev', label: 'Gross Std Dev', term: 'gross' },
  { key: 'netStdDev', label: 'Net Std Dev', term: 'net' },
  { key: 'varAlpha', label: 'VaR', term: 'var' },
  { key: 'tvarAlpha', label: 'TVaR', term: 'tvar' },
]

export function createStatsPanel(container) {
  container.innerHTML = `
    <div class="stats-grid">
      ${ROWS.map(
        (r) => `
        <div class="stat-tile" data-key="${r.key}">
          <div class="stat-label">${r.label} ${infoIcon(r.term)}</div>
          <div class="stat-value mono">—</div>
        </div>`,
      ).join('')}
      <div class="stat-tile stat-tile--ceded" data-key="cededPct">
        <div class="stat-label">Ceded % ${infoIcon('ceded')}</div>
        <div class="stat-value mono">—</div>
      </div>
    </div>
  `

  return {
    update(stats) {
      for (const row of ROWS) {
        const el = container.querySelector(`[data-key="${row.key}"] .stat-value`)
        if (el) el.textContent = formatCurrency(stats[row.key])
      }
      const cededEl = container.querySelector('[data-key="cededPct"] .stat-value')
      if (cededEl) cededEl.textContent = formatPercent(stats.cededPct)
    },
  }
}
