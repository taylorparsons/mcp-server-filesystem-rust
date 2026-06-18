# PRD: mcp-server-filesystem-rust

## Product Summary
- `mcp-server-filesystem-rust` is a Rust MCP filesystem server that exposes local file and directory tools over stdio. (Sources: CR-20260224-0001)

## Completed Work
- Reusability review completed: the project is a single-purpose filesystem server with a smaller reusable MCP protocol layer. (Sources: CR-20260224-0001; D-20260224-0001)
- A separate `mcp-server-template-rust` starter project was created as the reusable template output of that review. (Sources: CR-20260224-0002; D-20260224-0002)
- Version control bootstrap completed: the project now lives in local Git and is published as a private GitHub repository at `https://github.com/taylorparsons/mcp-server-filesystem-rust` with `main` tracking `origin/main`. (Sources: CR-20260618-1010, CR-20260618-1329; D-20260618-1010, D-20260618-1011, D-20260618-1329)
- Git workflow hardening completed: the repo now includes local security scripts in `scripts/security/`, a repo-specific `SECURITY.md`, `.pre-commit-config.yaml`, `.github/workflows/security.yml`, `CODEOWNERS`, and `.github/dependabot.yml`, and the repo-controlled audit checks pass. (Sources: CR-20260618-1342; D-20260618-1342, D-20260618-1343, D-20260618-1344)
- AI client setup docs completed: the README now includes portable setup instructions for Claude Code, Codex, and GitHub Copilot. (Sources: CR-20260618-1427; D-20260618-1427)

## Active Feature
- None.

## Verification
- Repository bootstrap is complete: the local checkout tracks `origin/main`, the remote is private, and the remote URL is `https://github.com/taylorparsons/mcp-server-filesystem-rust`. (Sources: CR-20260618-1010, CR-20260618-1329; D-20260618-1011, D-20260618-1329)
- Git workflow hardening is complete: the vendored quick audit passes with zero findings, the full audit has only manual follow-up recommendations for branch protection and GPG signing, the secret scan reports no secrets, and `cargo build --release` succeeds. (Sources: CR-20260618-1342; D-20260618-1343, D-20260618-1344)
- The git-workflow report is complete when `docs/reports/git-workflow-automation-report-20260618.md` summarizes the current branch status, hardening assets added, latest audit results, and remaining issues. (Sources: CR-20260618-1421; D-20260618-1421)
- Client usage docs are complete when the README includes clear setup examples for Claude Code, Codex, and GitHub Copilot using this server as a local stdio MCP. (Sources: CR-20260618-1427; D-20260618-1427)
