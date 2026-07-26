# Layers — A Reinsurance Lab

An interactive, single-page reinsurance Monte Carlo playground for O Level /
A Level Actuarial Science students, built as a standalone static web app
alongside (but fully decoupled from) this repo's Rust DRS-Engine.

Drag the frequency/severity sliders, build a chain of Quota Share / Risk XOL
/ Aggregate XOL layers, and watch simulated claims fall through them —
gross vs net loss distributions, VaR/TVaR, and a Monte Carlo convergence
chart all update live.

Built and maintained by [Aletheia Consulting](https://aletheia-consulting.co.uk)
as a demonstration of simulation/data engineering depth, alongside its role as
an actuarial teaching tool.

## Develop

```bash
npm install
npm run dev
```

## Build / preview

```bash
npm run build      # tsc (type-checks src/) + vite build -> dist/
npm run preview
```

## Testing

The simulation core (`src/sim/`) is a from-scratch JavaScript port of the
Rust engine's formulas (`crates/drs-core/src/{analytics,contracts,inuring,distributions}.rs`),
not a build of the Rust code itself. Two scripts guard that port:

```bash
npx tsx scripts/validate.ts                          # checks sim/ against the Rust unit tests' known values
node scripts/e2e.mjs http://localhost:4173/ /tmp      # Playwright interaction test against a running preview build
```

`e2e.mjs` needs a preview server running first (`npm run build && npm run preview`)
and needs Playwright's browsers installed once via `npx playwright install chromium`.

## Deploy

Static site, no server/API — deploys as-is to Vercel or Netlify.

**Vercel:** import the repo, set **Root Directory** to `web`, framework
preset "Vite" (auto-detected). `vercel.json` in this folder pins the build
command/output directory.

**Netlify:** `netlify.toml` in this folder sets base=`web`, build
command, and publish directory — just connect the repo.
