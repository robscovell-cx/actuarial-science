import { chromium } from 'playwright'

const BASE = process.argv[2] || 'http://localhost:4173/'
const SHOT_DIR = process.argv[3] || '/tmp'

let failures = 0
function assert(cond, msg) {
  if (!cond) {
    failures++
    console.log(`FAIL: ${msg}`)
  } else {
    console.log(`PASS: ${msg}`)
  }
}

function parseMoney(text) {
  return Number(text.replace(/[^0-9.-]/g, ''))
}

const browser = await chromium.launch()

async function freshPage(extraContextOpts = {}) {
  const context = await browser.newContext({ viewport: { width: 1400, height: 900 }, ...extraContextOpts })
  const page = await context.newPage()
  const errors = []
  page.on('console', (m) => {
    if (m.type() === 'error') errors.push(m.text())
  })
  page.on('pageerror', (e) => errors.push(`pageerror: ${e.message}`))
  return { context, page, errors }
}

// --- 1. Textbook Example @ 100k iterations vs README's CLI Quick Start numbers ---
{
  const { context, page, errors } = await freshPage()
  await page.goto(BASE, { waitUntil: 'networkidle' })
  await page.selectOption('#iterations-select', '100000')
  await page.waitForTimeout(2000)
  const grossMean = parseMoney(await page.textContent('[data-key="grossMean"] .stat-value'))
  const netMean = parseMoney(await page.textContent('[data-key="netMean"] .stat-value'))
  console.log(`Textbook Example @100k: grossMean=${grossMean} netMean=${netMean}`)
  assert(Math.abs(grossMean - 508583) / 508583 < 0.03, `grossMean within 3% of README's 508,583 (got ${grossMean})`)
  assert(Math.abs(netMean - 377342) / 377342 < 0.03, `netMean within 3% of README's 377,342 (got ${netMean})`)
  assert(errors.length === 0, `no console errors (got ${JSON.stringify(errors)})`)
  await context.close()
}

// --- 2. Slider drag triggers debounced resample ---
{
  const { context, page } = await freshPage()
  await page.goto(BASE, { waitUntil: 'networkidle' })
  const before = await page.textContent('[data-key="grossMean"] .stat-value')
  const lambdaSlider = page.locator('.dist-block[data-kind="frequency"] input[type=range]')
  await lambdaSlider.fill('10')
  await page.waitForTimeout(400)
  const after = await page.textContent('[data-key="grossMean"] .stat-value')
  assert(before !== after, `changing lambda slider changes Gross Mean (before=${before} after=${after})`)
  await context.close()
}

// --- 3. Add / remove / reorder layers ---
{
  const { context, page } = await freshPage()
  await page.goto(BASE, { waitUntil: 'networkidle' })
  const cededBefore = await page.textContent('[data-key="cededPct"] .stat-value')

  await page.selectOption('#add-layer-type', 'QuotaShare')
  await page.click('#add-layer-btn')
  await page.waitForTimeout(150)
  const cardCountAfterAdd = await page.locator('.layer-card').count()
  assert(cardCountAfterAdd === 4, `layer count is 4 after adding one (got ${cardCountAfterAdd})`)

  const cededAfterAdd = await page.textContent('[data-key="cededPct"] .stat-value')
  assert(cededBefore !== cededAfterAdd, `Ceded % changes after adding a layer (before=${cededBefore} after=${cededAfterAdd})`)

  // reorder: move last card up
  await page.locator('.layer-card').last().locator('[data-action="up"]').click()
  await page.waitForTimeout(150)
  const firstBadgeAfterReorder = await page.locator('.layer-card').nth(2).locator('.layer-type-badge').textContent()
  assert(firstBadgeAfterReorder.includes('Quota Share'), `reordering moved the new Quota Share layer up (got "${firstBadgeAfterReorder}")`)

  // delete it
  await page.locator('.layer-card').nth(2).locator('[data-action="delete"]').click()
  await page.waitForTimeout(150)
  const cardCountAfterDelete = await page.locator('.layer-card').count()
  assert(cardCountAfterDelete === 3, `layer count back to 3 after delete (got ${cardCountAfterDelete})`)
  await context.close()
}

// --- 4. Preset switching ---
{
  const { context, page } = await freshPage()
  await page.goto(BASE, { waitUntil: 'networkidle' })
  await page.selectOption('#preset-select', '1') // Catastrophe-Heavy
  await page.waitForTimeout(300)
  const distType = await page.locator('.dist-block[data-kind="severity"] select').inputValue()
  assert(distType === 'pareto', `Catastrophe-Heavy preset selects Pareto severity (got ${distType})`)
  const layerCount = await page.locator('.layer-card').count()
  assert(layerCount === 2, `Catastrophe-Heavy preset has 2 layers (got ${layerCount})`)
  await context.close()
}

// --- 5. Reshuffle changes results ---
{
  const { context, page } = await freshPage()
  await page.goto(BASE, { waitUntil: 'networkidle' })
  const before = await page.textContent('[data-key="netMean"] .stat-value')
  await page.click('#reshuffle-btn')
  await page.waitForTimeout(300)
  const after = await page.textContent('[data-key="netMean"] .stat-value')
  assert(before !== after, `Reshuffle changes Net Mean (before=${before} after=${after})`)
  await context.close()
}

// --- 6. Tooltip open/close ---
{
  const { context, page } = await freshPage()
  await page.goto(BASE, { waitUntil: 'networkidle' })
  await page.locator('.info-icon').first().click()
  const popoverVisible = await page.locator('.info-popover').count()
  assert(popoverVisible === 1, `info popover opens on click`)
  await page.keyboard.press('Escape')
  const popoverAfterEscape = await page.locator('.info-popover').count()
  assert(popoverAfterEscape === 0, `info popover closes on Escape`)
  await context.close()
}

// --- 7. Money input formatting ---
{
  const { context, page } = await freshPage()
  await page.goto(BASE, { waitUntil: 'networkidle' })
  const attachmentInput = page.locator('.layer-card').nth(1).locator('input[data-field="attachment"]')
  await attachmentInput.fill('2500000')
  await attachmentInput.dispatchEvent('change')
  await page.waitForTimeout(100)
  const value = await attachmentInput.inputValue()
  assert(value === '2,500,000', `attachment input formats with commas on change (got "${value}")`)
  await context.close()
}

// --- 8. Replay convergence runs without error ---
{
  const { context, page, errors } = await freshPage()
  await page.goto(BASE, { waitUntil: 'networkidle' })
  await page.click('#replay-convergence-btn')
  await page.waitForTimeout(1600)
  assert(errors.length === 0, `no console errors during convergence replay (got ${JSON.stringify(errors)})`)
  await context.close()
}

// --- 9. Narrow viewport stacks layout ---
{
  const { context, page } = await freshPage({ viewport: { width: 390, height: 844 } })
  await page.goto(BASE, { waitUntil: 'networkidle' })
  await page.screenshot({ path: `${SHOT_DIR}/e2e-mobile.png`, fullPage: true })
  const gridCols = await page.evaluate(() => getComputedStyle(document.querySelector('.workspace')).gridTemplateColumns)
  assert(gridCols.trim().split(' ').length === 1, `workspace grid collapses to 1 column at 390px (got "${gridCols}")`)
  await context.close()
}

// --- 10. prefers-reduced-motion shows static snapshot + caption ---
{
  const { context, page, errors } = await freshPage({ reducedMotion: 'reduce' })
  await page.goto(BASE, { waitUntil: 'networkidle' })
  await page.waitForTimeout(500)
  const caption = await page.textContent('#rain-caption')
  assert(caption.includes('reduced motion'), `rain caption mentions reduced motion (got "${caption}")`)
  await page.click('#replay-convergence-btn')
  await page.waitForTimeout(300)
  assert(errors.length === 0, `no console errors under prefers-reduced-motion (got ${JSON.stringify(errors)})`)
  await page.screenshot({ path: `${SHOT_DIR}/e2e-reduced-motion.png` })
  await context.close()
}

await browser.close()

console.log(`\n${failures === 0 ? 'ALL E2E CHECKS PASSED' : `${failures} E2E CHECK(S) FAILED`}`)
process.exit(failures === 0 ? 0 : 1)
