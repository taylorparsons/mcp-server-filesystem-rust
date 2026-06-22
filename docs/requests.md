# Customer Requests

## CR-20260224-0002
**Date:** 2026-02-24
**Source:** User (Taylor Parsons)
**Verbatim:** "yes" (scaffold a minimal MCP template project from the reusable protocol pieces)
**Context:** Following CR-20260224-0001 reusability review. User wants a clean starter project they can use as the base for any new MCP server.

---

## CR-20260224-0001
**Date:** 2026-02-24
**Source:** User (Taylor Parsons)
**Verbatim:** "is the code specific to one MCP or can I use it to create many"
**Context:** Reviewing `mcp-server-filesystem-rust` to determine if it can serve as a general foundation for building multiple MCP servers across different domains.

---

## CR-20260618-1010
**Date:** 2026-06-18
**Source:** User (Taylor Parsons)
**Verbatim:** "git init /Volumes/T9/code/mcp-server-filesystem-rust and create a private remote project on https://github.com/taylorparsons/ with an MIT liscense"
**Context:** Bootstrap version control for the standalone filesystem MCP server and publish it as a private GitHub repository under `taylorparsons`.

---

## CR-20260618-1329
**Date:** 2026-06-18
**Source:** User (Taylor Parsons)
**Verbatim:** "try again I was told that it was authorized" plus successful `gh auth login -h github.com` output confirming login as `taylorparsons`
**Context:** Resume the blocked publish step now that GitHub CLI authentication has succeeded. One-time device code was omitted from this log.

---

## CR-20260618-1342
**Date:** 2026-06-18
**Source:** User (Taylor Parsons)
**Verbatim:** "apply $git-workflow-automation to /Volumes/T9/code/mcp-server-filesystem-rust"
**Context:** Apply the Git workflow automation skill to harden the repository itself with durable, repo-contained security and workflow guardrails.

---

## CR-20260618-1421
**Date:** 2026-06-18
**Source:** User (Taylor Parsons)
**Verbatim:** "create a report"
**Context:** Produce a durable report summarizing the current git-workflow-automation state of `mcp-server-filesystem-rust`, including current audit outputs and remaining follow-up items.

---

## CR-20260618-1427
**Date:** 2026-06-18
**Source:** User (Taylor Parsons)
**Verbatim:** "can you add instructions for how people can use with claude, codex and copilot?"
**Context:** Add end-user documentation showing how to configure this stdio MCP server in Claude Code, Codex, and GitHub Copilot using current official client patterns.

---

## CR-20260622-1009
**Date:** 2026-06-22
**Source:** User (Taylor Parsons)
**Verbatim:** "fix the audit false positives, gate CodeQL/dependency-review on repo capabilities, and leave main green only for meaningful failures"
**Context:** Follow up on recent `security.yml` workflow reviews showing that the vendored repository audit reports tool-self false positives and that CodeQL and dependency review fail when the private repository does not have the required GitHub security features enabled.

---

## CR-20260622-1016
**Date:** 2026-06-22
**Source:** User (Taylor Parsons)
**Verbatim:** "merge to main and push to remote"
**Context:** Publish the completed security workflow signal-hardening work now. The local checkout is already on `main`, so the requested action is to commit the current scoped worktree and push `main` to `origin`.

---

## CR-20260622-1212
**Date:** 2026-06-22
**Source:** User (Taylor Parsons)
**Verbatim:** "yes fix it"
**Context:** Follow up on the rerun of `security.yml`, which now only fails because the committed regression test file contains the literal absolute-path detector strings and triggers the repo audit.
