# Feature Spec: 20260618-agent-client-usage-docs

Status: Done
Created: 2026-06-18 14:27 PDT
Inputs: CR-20260618-1427
Decisions: D-20260618-1427

## Summary
- Add README guidance showing how to configure this stdio MCP server in Claude Code, Codex, and GitHub Copilot using portable examples.

## User Stories & Acceptance

### US1: AI client setup docs (Priority: P1)
Narrative:
- As a developer evaluating this MCP server, I want copyable setup examples for the major coding agents I use, so I can connect the server without guessing client-specific config format.

Acceptance scenarios:
1. Given the README, when a developer looks for adoption guidance, then they can find a section for Claude Code, Codex, and GitHub Copilot. (Verifies: FR-001, FR-002, FR-003)
2. Given the setup examples, when a developer copies them, then they see placeholders for server path and allowed roots rather than machine-specific local paths. (Verifies: FR-004)

## Requirements

Functional requirements:
- FR-001: The README MUST include setup guidance for Claude Code using the current `.mcp.json` project-scoped pattern. (Sources: CR-20260618-1427; D-20260618-1427)
- FR-002: The README MUST include setup guidance for Codex using the current `config.toml` or `codex mcp add` stdio pattern. (Sources: CR-20260618-1427; D-20260618-1427)
- FR-003: The README MUST include setup guidance for GitHub Copilot using the current `copilot mcp add` stdio pattern. (Sources: CR-20260618-1427; D-20260618-1427)
- FR-004: The examples MUST use portable placeholders and explain what values users need to replace. (Sources: CR-20260618-1427; D-20260618-1427)
