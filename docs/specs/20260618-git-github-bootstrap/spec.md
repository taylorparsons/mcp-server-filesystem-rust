# Feature Spec: 20260618-git-github-bootstrap

Status: Active
Created: 2026-06-18 10:10 PDT
Inputs: CR-20260618-1010, CR-20260618-1329
Decisions: D-20260618-1010, D-20260618-1011, D-20260618-1012, D-20260618-1329

## Summary
- Bootstrap `mcp-server-filesystem-rust` as a proper Git repository and publish it as a private GitHub project without polluting version control with local build artifacts.

## User Stories & Acceptance

### US1: Local Git bootstrap (Priority: P1)
Narrative:
- As the repository owner, I want this local project initialized as a clean Git repository, so that I can version and publish the existing Rust MCP server safely.

Acceptance scenarios:
1. Given the existing project files, when Git is initialized and the first commit is created, then the working tree is a valid Git repository with tracked source, docs, and config files. (Verifies: FR-001, FR-002)
2. Given local Rust build outputs and Finder artifacts, when `.gitignore` is applied, then `target/` and `.DS_Store` files are not tracked in the initial commit. (Verifies: FR-003)
3. Given the initialized local repository, when the private GitHub repository is created and connected as `origin`, then the remote points at `taylorparsons/mcp-server-filesystem-rust` and the initial commit can be pushed there. (Verifies: FR-004, FR-005)

## Requirements

Functional requirements:
- FR-001: The repository MUST initialize Git in `/Volumes/T9/code/mcp-server-filesystem-rust` without altering the existing source layout. (Sources: CR-20260618-1010; D-20260618-1010)
- FR-002: The initial Git history MUST capture the current project files needed to build and understand the server, including source, manifests, README, and ATHENA docs. (Sources: CR-20260618-1010; D-20260618-1011)
- FR-003: The repository MUST include ignore rules that exclude Rust build artifacts and `.DS_Store` files from version control. (Sources: CR-20260618-1010; D-20260618-1011)
- FR-004: The repository MUST include the MIT license text in a root `LICENSE` file. (Sources: CR-20260618-1010; D-20260618-1011)
- FR-005: The repository MUST be connected to a private GitHub repository under `taylorparsons/mcp-server-filesystem-rust`. (Sources: CR-20260618-1010, CR-20260618-1329; D-20260618-1010, D-20260618-1011, D-20260618-1012, D-20260618-1329)

## Edge cases
- If GitHub repository creation cannot complete because authentication is invalid, the local repository bootstrap must still finish cleanly and the blockage must be recorded in `docs/progress.txt`. (Verifies: FR-005)
