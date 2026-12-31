#!/usr/bin/env python3
"""
Detect whether GitHub security workflow features are supported for this repository.

This probe is designed for GitHub Actions so unsupported features can be skipped
cleanly instead of failing the workflow on repositories that do not have the
required GitHub security products enabled.
"""

import argparse
import json
import os
import sys
import urllib.error
import urllib.request


API_VERSION = "2026-03-10"


def status_enabled(section):
    return isinstance(section, dict) and section.get("status") == "enabled"


def derive_capabilities(repo_payload, dependency_graph_enabled):
    repo_private = bool(repo_payload.get("private"))
    security_and_analysis = repo_payload.get("security_and_analysis") or {}

    code_security_enabled = status_enabled(security_and_analysis.get("code_security"))
    advanced_security_enabled = status_enabled(
        security_and_analysis.get("advanced_security")
    )
    code_security_available = (
        not repo_private or code_security_enabled or advanced_security_enabled
    )

    return {
        "codeql_enabled": code_security_available,
        "dependency_graph_enabled": dependency_graph_enabled,
        "dependency_review_enabled": dependency_graph_enabled and code_security_available,
        "repo_private": repo_private,
        "code_security_enabled": code_security_enabled,
        "advanced_security_enabled": advanced_security_enabled,
    }


def api_request(url, token):
    request = urllib.request.Request(
        url,
        headers={
            "Accept": "application/vnd.github+json",
            "Authorization": f"Bearer {token}",
            "X-GitHub-Api-Version": API_VERSION,
        },
    )
    try:
        with urllib.request.urlopen(request) as response:
            return response.status, response.read().decode("utf-8")
    except urllib.error.HTTPError as err:
        return err.code, err.read().decode("utf-8")


def fetch_repo_payload(repository, token):
    url = f"https://api.github.com/repos/{repository}"
    status, body = api_request(url, token)
    if status != 200:
        print(
            f"warning: could not fetch repository metadata ({status}); treating advanced features as unsupported",
            file=sys.stderr,
        )
        return {"private": True, "security_and_analysis": None}
    return json.loads(body)


def probe_dependency_graph(repository, token):
    url = f"https://api.github.com/repos/{repository}/dependency-graph/sbom"
    status, _body = api_request(url, token)
    return status == 200


def write_outputs(output_path, capabilities):
    with open(output_path, "a", encoding="utf-8") as handle:
        for key, value in capabilities.items():
            if isinstance(value, bool):
                serialized = "true" if value else "false"
            else:
                serialized = str(value)
            handle.write(f"{key}={serialized}\n")


def main():
    parser = argparse.ArgumentParser(
        description="Detect GitHub security capabilities for workflow gating"
    )
    parser.add_argument("--repository", required=True, help="owner/name repository slug")
    parser.add_argument(
        "--output",
        default=os.environ.get("GITHUB_OUTPUT"),
        help="Path to GitHub Actions output file",
    )
    args = parser.parse_args()

    token = os.environ.get("GITHUB_TOKEN")
    if not token:
        print("warning: GITHUB_TOKEN not set; treating advanced features as unsupported", file=sys.stderr)
        capabilities = derive_capabilities(
            {"private": True, "security_and_analysis": None},
            dependency_graph_enabled=False,
        )
    else:
        repo_payload = fetch_repo_payload(args.repository, token)
        dependency_graph_enabled = probe_dependency_graph(args.repository, token)
        capabilities = derive_capabilities(repo_payload, dependency_graph_enabled)

    print(json.dumps(capabilities, indent=2))

    if args.output:
        write_outputs(args.output, capabilities)


if __name__ == "__main__":
    main()
