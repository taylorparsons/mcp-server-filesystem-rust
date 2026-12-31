# Security Policy

## Reporting a Vulnerability

Do not open a public GitHub issue for a security vulnerability in this repository.

Use one of these private paths instead:

1. Open a private GitHub security advisory for `taylorparsons/mcp-server-filesystem-rust`.
2. Contact the repository owner directly through GitHub if advisory reporting is unavailable.

Include:

- A clear description of the issue
- Impact and affected surface
- Reproduction steps or proof of concept
- Suggested remediation if you have one

## Scope

This repository is a local filesystem MCP server. The highest-risk areas are:

- path validation and directory escape handling
- file overwrite and move behavior
- media and text file reads across allowed roots
- any future authentication, network, or command-execution additions

## Contributor Security Checklist

Before opening a pull request:

- Run `python3 scripts/security/scan_for_secrets.py --all`
- Run `python3 scripts/security/audit_repository_security.py --quick --path .`
- Run `cargo build --release`
- Confirm no secrets, personal absolute paths, or ignored artifacts are staged

## Supported Versions

Security fixes are applied to the latest `main` branch state of this repository.

## Repository Security Controls

This repository includes:

- local secret scanning under `scripts/security/`
- pre-commit automation in `.pre-commit-config.yaml`
- GitHub Actions security scanning in `.github/workflows/security.yml`

Recommended GitHub settings outside the repo:

- branch protection on `main`
- secret scanning and Dependabot enabled
- private vulnerability reporting enabled
