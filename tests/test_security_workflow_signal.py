import importlib.util
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest import mock


REPO_ROOT = Path(__file__).resolve().parents[1]
AUDIT_MODULE_PATH = REPO_ROOT / "scripts" / "security" / "audit_repository_security.py"
CAPABILITIES_MODULE_PATH = (
    REPO_ROOT / "scripts" / "security" / "detect_github_security_capabilities.py"
)
ABS_USERS = "/" + "Users" + "/"
ABS_HOME = "/" + "home" + "/"
ABS_PATH_DETECTOR = f"{ABS_USERS}|{ABS_HOME}"


def load_module(path: Path, module_name: str):
    spec = importlib.util.spec_from_file_location(module_name, path)
    if spec is None or spec.loader is None:
        raise RuntimeError(f"Could not load module from {path}")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


class AuditFalsePositiveTests(unittest.TestCase):
    def setUp(self):
        self.audit_module = load_module(AUDIT_MODULE_PATH, "audit_repository_security")

    def test_git_history_scan_excludes_tooling_paths(self):
        auditor = self.audit_module.SecurityAuditor(REPO_ROOT)
        calls = []

        def fake_run(cmd, capture_output=False, text=False, cwd=None):
            calls.append(cmd)
            return subprocess.CompletedProcess(cmd, 0, "", "")

        with mock.patch.object(self.audit_module.subprocess, "run", side_effect=fake_run):
            auditor.check_for_secrets_in_history()

        git_log_calls = [cmd for cmd in calls if cmd[:2] == ["git", "log"]]
        self.assertTrue(git_log_calls, "expected git log probes to run")
        for cmd in git_log_calls:
            self.assertIn("--", cmd)
            self.assertIn(":(exclude)scripts/security/**", cmd)
            self.assertIn(":(exclude)docs/**", cmd)
            self.assertIn(":(exclude).pre-commit-config.yaml", cmd)

    def test_sensitive_file_patterns_ignore_repo_security_tooling(self):
        auditor = self.audit_module.SecurityAuditor(REPO_ROOT)
        tracked_files = "scripts/security/scan_for_secrets.py\n.env\n"

        with mock.patch.object(
            self.audit_module.subprocess,
            "run",
            return_value=subprocess.CompletedProcess(
                ["git", "ls-files"], 0, tracked_files, ""
            ),
        ):
            auditor.check_sensitive_file_patterns()

        critical_titles = [finding["title"] for finding in auditor.findings["critical"]]
        self.assertNotIn(
            "Sensitive file tracked: scripts/security/scan_for_secrets.py",
            critical_titles,
        )
        self.assertIn("Sensitive file tracked: .env", critical_titles)

    def test_absolute_path_check_ignores_known_detector_files(self):
        with tempfile.TemporaryDirectory() as tmpdir:
            repo_path = Path(tmpdir)
            (repo_path / "scripts" / "security").mkdir(parents=True)
            (repo_path / ".pre-commit-config.yaml").write_text(
                f"entry: bash -c 'git diff --cached | grep -qE \"{ABS_PATH_DETECTOR}\"'\n"
            )
            (repo_path / "scripts" / "security" / "audit_repository_security.py").write_text(
                f'pattern = "{ABS_PATH_DETECTOR}"\n'
            )

            auditor = self.audit_module.SecurityAuditor(repo_path)
            tracked_files = (
                ".pre-commit-config.yaml\nscripts/security/audit_repository_security.py\n"
            )

            with mock.patch.object(
                self.audit_module.subprocess,
                "run",
                return_value=subprocess.CompletedProcess(
                    ["git", "ls-files"], 0, tracked_files, ""
                ),
            ):
                auditor.check_for_absolute_paths()

        self.assertEqual([], auditor.findings["high"])

    def test_this_test_source_does_not_embed_absolute_path_detector_literals(self):
        source = Path(__file__).read_text()
        self.assertNotIn(ABS_USERS, source)
        self.assertNotIn(ABS_HOME, source)


class GitHubCapabilityProbeTests(unittest.TestCase):
    def setUp(self):
        self.capabilities_module = load_module(
            CAPABILITIES_MODULE_PATH, "detect_github_security_capabilities"
        )

    def test_private_repo_without_security_features_disables_capability_gated_jobs(self):
        capabilities = self.capabilities_module.derive_capabilities(
            {
                "private": True,
                "security_and_analysis": None,
            },
            dependency_graph_enabled=False,
        )

        self.assertFalse(capabilities["codeql_enabled"])
        self.assertFalse(capabilities["dependency_review_enabled"])

    def test_public_repo_with_dependency_graph_runs_capability_gated_jobs(self):
        capabilities = self.capabilities_module.derive_capabilities(
            {
                "private": False,
                "security_and_analysis": None,
            },
            dependency_graph_enabled=True,
        )

        self.assertTrue(capabilities["codeql_enabled"])
        self.assertTrue(capabilities["dependency_review_enabled"])


if __name__ == "__main__":
    unittest.main()
