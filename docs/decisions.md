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

---

## D-20260618-1342
**Date:** 2026-06-18
**Request:** CR-20260618-1342
**Decision:** Track the skill application as feature `20260618-git-workflow-hardening`
**Rationale:** The prior Git bootstrap feature is complete. This is a new repo-hardening slice focused on durable workflow automation and security files.
**Impact:** Create a dedicated PRD/spec/tasks trail for security policy, pre-commit, CI security scanning, and audit cleanup.

---

## D-20260618-1343
**Date:** 2026-06-18
**Request:** CR-20260618-1342
**Decision:** Apply the skill in a repo-contained way by vendoring the security scripts locally and adapting the templates for a Rust project
**Rationale:** The skill templates point at external skill paths and generic Python/JavaScript workflows. Keeping scripts and workflow references inside the repo makes the setup portable and executable for any fresh clone.
**Impact:** Add `scripts/security/`, `.pre-commit-config.yaml`, `.github/workflows/security.yml`, and `SECURITY.md`; adapt the workflow to Rust and the hooks to local script paths.

---

## D-20260618-1344
**Date:** 2026-06-18
**Request:** CR-20260618-1342
**Decision:** Exclude ATHENA trace files from the vendored absolute-path audit and suppress regex-literal false positives in the vendored secret scanner
**Rationale:** The repo keeps append-only request and progress logs that intentionally preserve user commands and local paths. Those traces are not runtime configuration. The secret scanner also matched its own regex patterns as database credentials, which is a tooling false positive rather than a real leak.
**Impact:** Keep the audit focused on runtime source and user-facing files such as `README.md`, while allowing ATHENA traceability to stay intact.

---

## D-20260618-1421
**Date:** 2026-06-18
**Request:** CR-20260618-1421
**Decision:** Write the report to `docs/reports/git-workflow-automation-report-20260618.md`
**Rationale:** The user asked for a report, and this location keeps the artifact inside the repo, easy to review, and separate from append-only ATHENA logs.
**Impact:** The report can summarize both the successful hardening work and the current remaining issues without changing runtime behavior.

---

## D-20260618-1427
**Date:** 2026-06-18
**Request:** CR-20260618-1427
**Decision:** Document client setup in the README with one section covering Claude Code, Codex, and GitHub Copilot
**Rationale:** These instructions belong in the primary entrypoint doc because they are part of basic adoption, and a single section keeps the examples easy to compare.
**Impact:** Add portable configuration examples with placeholders instead of machine-specific paths.

---

## D-20260622-1009
**Date:** 2026-06-22
**Request:** CR-20260622-1009
**Decision:** Track this repair work as follow-up feature `20260622-security-workflow-signal`
**Rationale:** The original hardening feature established the repo-local security baseline, but the current failures are a new signal-quality problem: false positives in the vendored audit plus unsupported GitHub security jobs running unconditionally.
**Impact:** Create a dedicated spec/tasks trail for audit false-positive suppression, GitHub capability detection, and workflow gating.

---

## D-20260622-1010
**Date:** 2026-06-22
**Request:** CR-20260622-1009
**Decision:** Gate CodeQL and dependency review via a repo-local capability probe instead of static workflow enablement
**Rationale:** Support for CodeQL and dependency review depends on mutable GitHub repository settings. A capability probe lets the workflow skip unsupported jobs cleanly while still running meaningful local checks such as the repo audit, secret scan, and Rust build.
**Impact:** Add a small repo-local script that derives capability flags from GitHub repository metadata, then use those outputs to conditionally run workflow jobs.

---

## D-20260622-1016
**Date:** 2026-06-22
**Request:** CR-20260622-1016
**Decision:** Commit and push the verified workflow-signal hardening changes directly on `main`
**Rationale:** The user explicitly asked to merge to `main` and push to the remote, and the local checkout is already on `main` with only the scoped changes from feature `20260622-security-workflow-signal`.
**Impact:** Run a fresh verification pass in this publish turn, then stage the full scoped worktree, create one commit on `main`, and push `origin/main`.

---

## D-20260622-1212
**Date:** 2026-06-22
**Request:** CR-20260622-1212
**Decision:** Keep the audit behavior strict and instead rewrite the regression test fixture so it no longer embeds the absolute-path detector literals directly in committed source
**Rationale:** The remaining failure is in test source, not production behavior. Broadening the audit allowlist to skip test files would weaken the signal more than necessary.
**Impact:** Add a regression check for the test source itself, then compose the detector strings dynamically inside the test fixture so the test still exercises the audit logic without tripping the real audit.
