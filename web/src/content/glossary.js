// Centralized plain-English copy for every technical term the UI surfaces
// via an (i) tooltip. Kept in one file so copy can be iterated on without
// touching component code.

export const glossary = {
  frequency: {
    short: 'How many claims happen',
    long: 'The number of claims an insurer expects in a year — a random count, not a fixed number. Some years bring none, some years bring several.',
  },
  severity: {
    short: 'How big each claim is',
    long: 'The loss amount of a single claim, once it happens. Frequency and severity are drawn separately, then combined.',
  },
  poisson: {
    short: 'A simple claim-count model',
    long: 'Poisson(λ): claims happen independently at an average rate λ per year. Good for everyday, unremarkable risks.',
  },
  negative_binomial: {
    short: 'A claim-count model with extra variability',
    long: "Negative Binomial: like Poisson, but allows year-to-year claim counts to swing more widely than Poisson would — useful when a portfolio's risk itself varies.",
  },
  lognormal: {
    short: 'A common claim-size model',
    long: 'Lognormal: most claims are small-to-moderate, with a long right tail of occasional large ones. The classic default for claim severity.',
  },
  pareto: {
    short: 'A heavy-tailed claim-size model',
    long: 'Pareto: used for losses where truly enormous claims are more likely than a Lognormal would suggest — catastrophe and liability risks often look like this.',
  },
  weibull: {
    short: 'A flexible claim-size model',
    long: 'Weibull: can look like many different shapes depending on its parameters, from tight and small to spread and skewed.',
  },
  quotaShare: {
    short: 'Reinsurer takes a fixed slice of every claim',
    long: 'Quota Share (QS): the reinsurer pays a fixed percentage of every single loss, no matter its size. R = share × loss.',
  },
  riskXOL: {
    short: 'Reinsurer covers one claim above a threshold',
    long: 'Risk Excess of Loss: the reinsurer pays the part of one claim between the attachment point and attachment+limit. Below the attachment, the insurer keeps it all; above the limit, the insurer is back on the hook.',
  },
  aggregateXOL: {
    short: 'Reinsurer covers the whole year above a threshold',
    long: "Aggregate Excess of Loss: the attachment and limit apply to the sum of all claims in the year, not one claim at a time — protection against a bad year overall, even if no single claim was huge.",
  },
  attachment: {
    short: 'Where reinsurance cover starts',
    long: 'Attachment point: the loss level below which the insurer retains everything. Reinsurance only pays above this point.',
  },
  limit: {
    short: 'Where reinsurance cover stops',
    long: "Limit: how much the reinsurer will pay above the attachment point, before the insurer is exposed again.",
  },
  monteCarlo: {
    short: 'Simulating many possible years',
    long: "Monte Carlo simulation: instead of one guess, simulate thousands of possible years using random draws, then look at the spread of outcomes.",
  },
  convergence: {
    short: 'More simulated years = a steadier estimate',
    long: 'As the number of simulated iterations grows, the running average settles down towards the true expected value — that settling is convergence.',
  },
  var: {
    short: 'A loss level rarely exceeded',
    long: 'Value at Risk (VaR): the loss level you would only expect to be exceeded (1 − confidence) of the time, e.g. 5% of years at the 95% level.',
  },
  tvar: {
    short: 'The average of the worst outcomes',
    long: 'Tail Value at Risk (TVaR): the average loss in the worst-case years beyond the VaR threshold — a harsher, more complete view of tail risk than VaR alone.',
  },
  ceded: {
    short: 'The share reinsurance takes off the insurer',
    long: 'Ceded: the portion of gross loss that reinsurance absorbs. Ceded % = 1 − (net mean ÷ gross mean).',
  },
  gross: {
    short: "Before reinsurance",
    long: 'The loss amount before any reinsurance contract pays anything.',
  },
  net: {
    short: 'After reinsurance',
    long: "What the insurer actually retains after every reinsurance layer's payout has been deducted.",
  },
  inuring: {
    short: 'The order layers apply in',
    long: "Inuring: the order in which reinsurance layers net against each other. A layer 'inures to the benefit of' a later one when its payout is deducted before that later layer is evaluated — this lab always applies layers in the order you arrange them, top to bottom.",
  },
}
