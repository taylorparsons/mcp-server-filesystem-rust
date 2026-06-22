# Feature Spec: 20260622-security-workflow-signal

Status: Done
Created: 2026-06-22 10:09 PDT
Inputs: CR-20260622-1009, CR-20260622-1212
Decisions: D-20260622-1009, D-20260622-1010, D-20260622-1212

## Summary
- Repair the security workflow so the vendored repository audit distinguishes real repo findings from tool self-reference, and so GitHub capability-dependent jobs only run when the repository actually supports them.

## User Stories & Acceptance

### US1: Meaningful local audit signal (Priority: P1)
Narrative:
- As the repo owner, I want the local repository audit to fail only on meaningful repo risks, so the `Repository Audit` job does not bury true issues under self-inflicted noise from the audit tooling itself.

Acceptance scenarios:
1. Given the vendored audit tooling files and hook config are tracked in the repo, when the quick repository audit runs, then it does not flag those detector files just because they contain regex literals or intentional absolute-path match patterns. (Verifies: FR-001, FR-002)
2. Given the repo still contains no live working-tree secrets, when the workflow reaches the secret-scan step, then `scan_for_secrets.py --all --path .` still runs and reports no secrets. (Verifies: FR-001, FR-002)
3. Given the regression tests for audit false positives live in this repository, when the quick repository audit runs in CI, then those tests do not themselves contain the committed absolute-path detector literals that trigger a false positive. (Verifies: FR-002)

### US2: Capability-aware workflow gating (Priority: P1)
Narrative:
- As the repo owner, I want `CodeQL` and `Dependency Review` to run only when GitHub actually supports them for this repository, so `main` stays red only for meaningful build or security failures.

Acceptance scenarios:
1. Given a private repository without the required GitHub security features enabled, when `security.yml` runs, then `CodeQL` is skipped instead of failing on a configuration error. (Verifies: FR-003, FR-005)
2. Given a pull request on a repository without dependency-review support, when `security.yml` runs, then `Dependency Review` is skipped instead of failing the workflow. (Verifies: FR-004, FR-005)
3. Given a repository that does support these features, when the capability probe reports them enabled, then the workflow still runs `CodeQL` and `Dependency Review` normally. (Verifies: FR-003, FR-004)

## Requirements

Functional requirements:
- FR-001: The vendored repository audit MUST ignore tooling-only git history hits and detector-rule files so it no longer flags committed audit implementation details as live repo secrets. (Sources: CR-20260622-1009; D-20260622-1009)
- FR-002: The vendored repository audit MUST stop treating intentional path-detector files and the secret-scanner implementation filename as security findings while preserving meaningful runtime-file checks. (Sources: CR-20260622-1009; D-20260622-1009)
- FR-003: The repository MUST include a repo-local capability probe that derives whether `CodeQL` is supported for the current repository settings. (Sources: CR-20260622-1009; D-20260622-1010)
- FR-004: The repository MUST include a repo-local capability probe that derives whether dependency review is supported for the current repository settings. (Sources: CR-20260622-1009; D-20260622-1010)
- FR-005: `.github/workflows/security.yml` MUST use the capability probe outputs so `CodeQL` and `Dependency Review` only run when supported, while `Repository Audit`, `Rust Build`, and `Gitleaks` continue to run normally. (Sources: CR-20260622-1009; D-20260622-1010)

## Edge Cases
- Private repositories can report `security_and_analysis: null`; the capability probe should treat that as unsupported rather than failing the workflow. (Verifies: FR-003, FR-004, FR-005)
- Public repositories or future repos with GitHub Code Security / Advanced Security enabled should still allow `CodeQL` and dependency review to run. (Verifies: FR-003, FR-004)
