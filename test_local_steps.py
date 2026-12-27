import io
import json
import unittest
from contextlib import redirect_stdout
from types import SimpleNamespace
from unittest.mock import patch

import local_steps


class LocalPlanTests(unittest.TestCase):
    def test_multi_step(self):
        steps = local_steps.plan("Check Python, Node and Git versions and disk space")
        self.assertEqual(steps, ["Python version", "Node version", "Git version", "Disk space"])

    def test_no_shell_passthrough(self):
        for task in ["git status && whoami", "check disk space and delete files", "open Notepad", "git status; dir"]:
            self.assertEqual(local_steps.plan(task), [])

    def test_preview_and_stop(self):
        with patch.object(local_steps, "execute") as command, redirect_stdout(io.StringIO()):
            local_steps.run(["Git status"], False, SimpleNamespace(stopped=False))
            local_steps.run(["Git status"], True, SimpleNamespace(stopped=True))
            command.assert_not_called()

    def test_local_results(self):
        out = io.StringIO()
        with redirect_stdout(out):
            local_steps.run(local_steps.plan("Python version and disk space"), True, SimpleNamespace(stopped=False))
        result = json.loads(out.getvalue().split("SUNTAP_RESULT ")[1])
        self.assertEqual(result["status"], "done")
        self.assertIn("GiB free", result["summary"])
        self.assertIn("Python 3", result["summary"])
