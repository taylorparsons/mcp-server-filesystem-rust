# Tasks: 20260622-security-workflow-signal

Spec: docs/specs/20260622-security-workflow-signal/spec.md

## NEXT
- None.

## IN PROGRESS
- None.

## DONE
- [2026-06-22 10:13] T-001: Capture the follow-up signal-hardening scope and add failing tests for audit false positives plus GitHub capability detection. (Implements: FR-001, FR-002, FR-003, FR-004)
- [2026-06-22 10:13] T-002: Implement vendored audit fixes so the quick audit stops flagging tool-self history, scanner filenames, and intentional detector path patterns. (Implements: FR-001, FR-002)
- [2026-06-22 10:13] T-003: Add repo-capability detection and gate `CodeQL` / `Dependency Review` in `.github/workflows/security.yml`. (Implements: FR-003, FR-004, FR-005)
- [2026-06-22 10:13] T-004: Re-run the relevant local checks, reconcile PRD/spec status, and record the new workflow behavior. (Implements: FR-005)
- [2026-06-22 12:12] T-006: Remove the remaining test-file absolute-path false positive and re-verify the remote security workflow signal. (Implements: FR-002, FR-005)
