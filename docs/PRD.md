# PRD: mcp-server-filesystem-rust

## Product Summary
- `mcp-server-filesystem-rust` is a Rust MCP filesystem server that exposes local file and directory tools over stdio. (Sources: CR-20260224-0001)

## Completed Work
- Reusability review completed: the project is a single-purpose filesystem server with a smaller reusable MCP protocol layer. (Sources: CR-20260224-0001; D-20260224-0001)
- A separate `mcp-server-template-rust` starter project was created as the reusable template output of that review. (Sources: CR-20260224-0002; D-20260224-0002)
- Version control bootstrap completed: the project now lives in local Git and is published as a private GitHub repository at `https://github.com/taylorparsons/mcp-server-filesystem-rust` with `main` tracking `origin/main`. (Sources: CR-20260618-1010, CR-20260618-1329; D-20260618-1010, D-20260618-1011, D-20260618-1329)
- Git workflow hardening baseline completed: the repo now includes local security scripts in `scripts/security/`, a repo-specific `SECURITY.md`, `.pre-commit-config.yaml`, `.github/workflows/security.yml`, `CODEOWNERS`, and `.github/dependabot.yml`. Follow-up signal hardening is tracked separately because recent workflow reviews showed audit false positives and unsupported GitHub security jobs still leaving `main` red. (Sources: CR-20260618-1342, CR-20260622-1009; D-20260618-1342, D-20260618-1343, D-20260618-1344, D-20260622-1009)
- Security workflow signal hardening completed locally: the vendored audit now ignores tool-self false positives, the repo includes a GitHub capability probe, and `security.yml` gates `CodeQL` plus `Dependency Review` on repository support instead of failing unsupported runs. (Sources: CR-20260622-1009; D-20260622-1009, D-20260622-1010)
- AI client setup docs completed: the README now includes portable setup instructions for Claude Code, Codex, and GitHub Copilot. (Sources: CR-20260618-1427; D-20260618-1427)

## Active Feature
- None.

## Verification
- Repository bootstrap is complete: the local checkout tracks `origin/main`, the remote is private, and the remote URL is `https://github.com/taylorparsons/mcp-server-filesystem-rust`. (Sources: CR-20260618-1010, CR-20260618-1329; D-20260618-1011, D-20260618-1329)
- Git workflow hardening baseline is locally re-verified: `python3 scripts/security/audit_repository_security.py --quick --path .` now passes with zero findings, `python3 scripts/security/audit_repository_security.py --path .` reports only branch-protection and local GPG-signing follow-ups, `python3 scripts/security/scan_for_secrets.py --all --path .` reports no secrets, `python3 -m unittest tests.test_security_workflow_signal` passes, and `cargo build --locked --release` succeeds. A live GitHub Actions rerun is still pending until these changes are pushed. (Sources: CR-20260618-1342, CR-20260622-1009; D-20260618-1343, D-20260618-1344, D-20260622-1009, D-20260622-1010)
- The git-workflow report is complete when `docs/reports/git-workflow-automation-report-20260618.md` summarizes the current branch status, hardening assets added, latest audit results, and remaining issues. (Sources: CR-20260618-1421; D-20260618-1421)
- Client usage docs are complete when the README includes clear setup examples for Claude Code, Codex, and GitHub Copilot using this server as a local stdio MCP. (Sources: CR-20260618-1427; D-20260618-1427)
