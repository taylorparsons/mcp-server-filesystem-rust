# Feature Spec: 20260618-git-workflow-hardening

Status: Done
Created: 2026-06-18 13:42 PDT
Inputs: CR-20260618-1342
Decisions: D-20260618-1342, D-20260618-1343, D-20260618-1344

## Summary
- Apply the Git workflow automation skill to this repository by adding local security tooling, policy, hooks, and CI scanning that work for a Rust MCP server without depending on a separate skill checkout.

## User Stories & Acceptance

### US1: Repo-contained security baseline (Priority: P1)
Narrative:
- As the repo owner, I want the security workflow files and scripts to live in this repository, so a fresh clone can run the same audit, secret scan, and CI checks without external path dependencies.

Acceptance scenarios:
1. Given a fresh clone of the repository, when contributors inspect the repo root, then they can find a local `SECURITY.md`, `.pre-commit-config.yaml`, `.github/workflows/security.yml`, and security scripts under `scripts/security/`. (Verifies: FR-001, FR-002, FR-003, FR-004)
2. Given the current repository content, when the quick security audit is rerun after the hardening changes, then it no longer reports the current README absolute-path issue and `.gitignore` omissions. (Verifies: FR-005, FR-006)
3. Given the Rust project, when the security workflow is reviewed, then it targets Rust-appropriate checks instead of generic Python/JavaScript-only defaults. (Verifies: FR-003, FR-004)

## Requirements

Functional requirements:
- FR-001: The repository MUST contain local copies of the security audit and secret-scan scripts used by the Git workflow automation skill. (Sources: CR-20260618-1342; D-20260618-1343)
- FR-002: The repository MUST include a project-specific `SECURITY.md` with real reporting guidance that does not reference placeholder org names or fake contact details. (Sources: CR-20260618-1342; D-20260618-1343)
- FR-003: The repository MUST include a `.pre-commit-config.yaml` that references local repo scripts and enforces basic hygiene checks relevant to this project. (Sources: CR-20260618-1342; D-20260618-1343)
- FR-004: The repository MUST include a GitHub security workflow adapted for a Rust codebase and this repo’s local security scripts. (Sources: CR-20260618-1342; D-20260618-1343)
- FR-005: The repository MUST eliminate the current high-severity absolute-path audit result by removing runtime-doc examples in `README.md` and excluding ATHENA trace files from that specific audit check. (Sources: CR-20260618-1342; D-20260618-1343, D-20260618-1344)
- FR-006: The repository MUST extend `.gitignore` to cover the skill audit’s currently missing patterns for environment files and Python cache artifacts. (Sources: CR-20260618-1342; D-20260618-1343)
- FR-007: The vendored secret scanner MUST avoid flagging its own regex literal patterns as live database credentials. (Sources: CR-20260618-1342; D-20260618-1344)

## Edge cases
- The hardening files should be useful without requiring contributors to have the original skill checkout mounted at `/Users/...`. (Verifies: FR-001, FR-003, FR-004)
