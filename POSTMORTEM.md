# blik - POSTMORTEM

Fill-on-failure template. Do NOT keep a running log here. Copy the block below and fill it only when a
direction goes bad enough to revert, rewrite, or re-open a DESIGN decision. Pull the broken assumptions
from the relevant docs/journal/NNNN entry's assumptions ledger. The output is a DESIGN update so the
same failure cannot recur.

---

## <YYYY-MM-DD> - <short title>

### Trigger / symptom
What went wrong, observed. Exact error text if short.

### Timeline
What happened, in order.

### Root cause
The actual cause, not the symptom.

### Which assumptions broke
Cite the journal ledger bullets that turned out false ("Assumed X. Would break if Y." - and Y happened).

### Blast radius / recovery
What was affected, how it was reverted or fixed.

### DESIGN updates
Which DESIGN.md sections / decisions were amended so this cannot recur. Link them.

### Lessons
Durable takeaways. Candidate hard-rules for CLAUDE.md.
