# Traceability (How to follow the audit trail)

Start here:
1) Find the relevant raw request in `docs/requests.md` (CR-...).
2) Read linked interpretations and tradeoffs in `docs/decisions.md` (D-...).
3) Open the feature spec at `docs/specs/<FEATURE_ID>/spec.md`.
   - Requirements use IDs (`FR-...`) and include `Sources: CR-...; D-...`.
   - Acceptance scenarios include `Verifies: FR-...`.
4) Open the feature task list at `docs/specs/<FEATURE_ID>/tasks.md`.
   - Tasks include `Implements: FR-...`.
5) Review execution notes in `docs/progress.txt` for commands, outcomes, and completion.

This repository was not under Git when ATHENA was refreshed on 2026-06-18, so there is no derived `docs/audit/git-history.md` bootstrap trail for pre-Git history.
