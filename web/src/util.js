export function debounce(fn, ms) {
  let timer = null
  return (...args) => {
    clearTimeout(timer)
    timer = setTimeout(() => fn(...args), ms)
  }
}

export function formatCurrency(n) {
  const sign = n < 0 ? '-' : ''
  const abs = Math.abs(n)
  return `${sign}£${abs.toLocaleString('en-GB', { maximumFractionDigits: 0 })}`
}

export function formatPercent(n) {
  return `${(n * 100).toFixed(1)}%`
}
