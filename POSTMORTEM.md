# blik - POSTMORTEM

One entry per direction that went bad enough to revert, rewrite, or reopen a DESIGN
decision. Input = the assumptions + risks ledgers of the journal entries that bet on the
direction. Output = a DESIGN change (D-nnn superseded / added) so it cannot recur the same
way. Write it while the failure is fresh. No entry yet: nothing has been reverted (process
lessons so far became CLAUDE.md hard rules, each with its reason).

---

## <YYYY-MM-DD> - <short title>

### Trigger / symptom
What went wrong, observed. Exact error text if short.

### Timeline
What happened, in order.

### Root cause
The actual cause, not the symptom.

### Which assumptions broke
Cite the journal ledger bullets that turned out false ("Assumed X. Would break if Y." - and
Y happened), each with the D-nnn it bet on.

### Blast radius / recovery
What was affected, how it was reverted or fixed; the last known-good tag `vX.Y.Z`.

### DESIGN updates
D-nnn rows superseded, D-mmm rows added, sections changed.

### Lessons
Durable takeaways. Candidate hard-rules for CLAUDE.md.
