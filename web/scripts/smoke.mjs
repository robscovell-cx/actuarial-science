import { chromium } from 'playwright'

const url = process.argv[2] || 'http://localhost:4173/'
const shotPath = process.argv[3] || '/tmp/smoke.png'
const waitMs = Number(process.argv[4] || 500)

const browser = await chromium.launch()
const page = await browser.newPage({ viewport: { width: 1400, height: 900 } })

const consoleErrors = []
page.on('console', (msg) => {
  if (msg.type() === 'error') consoleErrors.push(msg.text())
})
page.on('pageerror', (err) => consoleErrors.push(`pageerror: ${err.message}`))

await page.goto(url, { waitUntil: 'networkidle' })
await page.waitForTimeout(waitMs)
await page.screenshot({ path: shotPath, fullPage: true })

console.log('Console errors:', consoleErrors.length ? consoleErrors : 'none')

await browser.close()
