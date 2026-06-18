# Decisions

## D-20260224-0002
**Date:** 2026-02-24
**Request:** CR-20260224-0002
**Decision:** Create new project `mcp-server-template-rust` at `/Volumes/T9/code/` — not inside the filesystem server repo
**Rationale:** Template is a standalone starter, not a fork. Placing it alongside the source keeps both independently usable.
**Scope:** Copy protocol plumbing only. Strip `parse_allowed_roots`, `absolute_path`, `path_to_string`, `system_time_to_unix`, base64/mime_guess deps. Include one commented placeholder tool to show the pattern.

---

## D-20260224-0001
**Date:** 2026-02-24
**Request:** CR-20260224-0001
**Decision:** Classify codebase as single-purpose + identify reusable protocol layer (~200 lines)
**Rationale:** Code is ~1,255 lines total. ~200 lines handle MCP wire protocol (reusable). ~1,000 lines are `std::fs` operations, path security, MIME detection — filesystem-specific. A shared framework abstraction would add complexity with no payoff; copy-the-pattern approach is better.
**Impact:** No code changes needed. Output is architectural guidance.

---

## D-20260618-1010
**Date:** 2026-06-18
**Request:** CR-20260618-1010
**Decision:** Track this work as feature `20260618-git-github-bootstrap` and use repository name `taylorparsons/mcp-server-filesystem-rust`
**Rationale:** The local project folder already uses `mcp-server-filesystem-rust`, so matching the GitHub repository name avoids later remote or package-name translation.
**Scope:** Bootstrap local Git state for the existing project, then connect it to a private GitHub repository under the user's account.

---

## D-20260618-1011
**Date:** 2026-06-18
**Request:** CR-20260618-1010
**Decision:** Add the MIT license and `.gitignore` locally, create the GitHub repository empty, and push the initial local commit
**Rationale:** The repo already has local source, docs, and README content. Creating the license on GitHub would introduce an extra remote-side bootstrap commit and force an avoidable sync step back into the local checkout.
**Impact:** The initial commit will include `LICENSE`, `.gitignore`, existing project files, and ATHENA docs while excluding build artifacts such as `target/` and `.DS_Store`.

---

## D-20260618-1012
**Date:** 2026-06-18
**Request:** CR-20260618-1010
**Decision:** Split the original combined publish task after the local initial commit because GitHub authentication is external-state dependent
**Rationale:** Local bootstrap is complete and verifiable, but private repository creation cannot succeed until `gh` is re-authenticated or the user approves a browser-based fallback. Recording the auth dependency as a distinct follow-up keeps the audit trail truthful.
**Impact:** Treat local Git initialization and the initial commit as done, and leave GitHub remote creation plus push as the remaining external follow-up.

---

## D-20260618-1329
**Date:** 2026-06-18
**Request:** CR-20260618-1329
**Decision:** Resume T-004 using the refreshed `gh` CLI session and keep the repo creation flow as a private empty remote plus pushed local `main`
**Rationale:** `gh auth status` now confirms a valid logged-in `taylorparsons` session with `repo` scope, so the earlier blocker is resolved and the original low-friction publish plan is now executable.
**Impact:** Proceed with `gh repo create`, then add `origin` if needed and push the existing local commit history.
