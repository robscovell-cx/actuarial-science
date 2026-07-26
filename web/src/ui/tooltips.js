import { glossary } from '../content/glossary.js'

let activePopover = null

function closeActive() {
  if (activePopover) {
    activePopover.remove()
    activePopover = null
  }
}

/** Renders an inline `(i)` info icon that opens a small popover with the
 * glossary entry for `termKey` on click/keyboard-activate. */
export function infoIcon(termKey) {
  const entry = glossary[termKey]
  if (!entry) return ''
  return `<button type="button" class="info-icon" data-term="${termKey}" aria-label="What is ${entry.short}?">i</button>`
}

/** Delegated click/keyboard handler — call once, on a static ancestor
 * (e.g. document.body), to make every current and future .info-icon work. */
export function initTooltips(root = document.body) {
  root.addEventListener('click', (e) => {
    const btn = e.target.closest('.info-icon')
    if (!btn) {
      if (!e.target.closest('.info-popover')) closeActive()
      return
    }
    e.stopPropagation()
    const wasOpenForThisButton = activePopover && activePopover.dataset.forTerm === btn.dataset.term
    closeActive()
    if (wasOpenForThisButton) return

    const entry = glossary[btn.dataset.term]
    if (!entry) return
    const pop = document.createElement('div')
    pop.className = 'info-popover'
    pop.dataset.forTerm = btn.dataset.term
    pop.setAttribute('role', 'tooltip')
    pop.innerHTML = `<strong>${entry.short}</strong><p>${entry.long}</p>`
    document.body.appendChild(pop)

    const rect = btn.getBoundingClientRect()
    const popRect = pop.getBoundingClientRect()
    let left = rect.left + window.scrollX
    if (left + popRect.width > window.innerWidth - 12) {
      left = window.innerWidth - popRect.width - 12
    }
    pop.style.left = `${Math.max(12, left)}px`
    pop.style.top = `${rect.bottom + window.scrollY + 8}px`

    activePopover = pop
  })

  document.addEventListener('keydown', (e) => {
    if (e.key === 'Escape') closeActive()
  })
}
