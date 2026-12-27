"""Compile explicit desktop diagnostics to fixed, read-only local operations."""
import json
import os
from pathlib import Path
import platform
import re
import shutil
import subprocess
import sys


def plan(task):
    text = re.sub(r"^(?:please )?(?:show|check|get|tell me|run|list) (?:me )?(?:the |my )?", "",
                  task.strip().lower().rstrip("?."))
    aliases = {
        "python": "Python version", "node": "Node version", "node.js": "Node version",
        "git": "Git version", "windows": "Windows version", "os": "Windows version",
        "git status": "Git status", "git branch": "Git branch", "disk space": "Disk space",
        "free disk space": "Disk space", "current directory": "Current directory",
        "working directory": "Current directory", "pwd": "Current directory",
        "dir": "Files", "files in current directory": "Files",
    }
    steps = []
    for part in re.split(r"\s*(?:, *(?:and )?| and then | then | and | & )\s*", text):
        part = re.sub(r"^(?:show|check|get|run) ", "", part.strip())
        name = re.sub(r" (?:--)?versions?$", "", part)
        if name not in aliases or (part == name and name in {"python","node","node.js","git","windows","os"}
                                   and "version" not in text):
            return []
        steps.append(aliases[name])
    return list(dict.fromkeys(steps))


def execute(step, folder):
    if step == "Windows version":
        return platform.platform()
    if step == "Current directory":
        return str(folder)
    if step == "Disk space":
        disk = shutil.disk_usage(folder)
        return f"{disk.free / 2**30:.1f} GiB free of {disk.total / 2**30:.1f} GiB"
    if step == "Files":
        return ", ".join(sorted(p.name for p in folder.iterdir())[:40]) or "Empty"
    programs = Path(os.environ.get("ProgramFiles", r"C:\Program Files"))
    git = programs / "Git/cmd/git.exe"
    argv = {
        "Python version": [sys.executable, "--version"],
        "Node version": [programs / "nodejs/node.exe", "--version"],
        "Git version": [git, "--version"],
        "Git branch": [git, "branch", "--show-current"],
        "Git status": [git, "--no-optional-locks", "-c", "core.fsmonitor=false",
                       "status", "--short", "--branch", "--ignore-submodules=all"],
    }[step]
    env = {k: v for k, v in os.environ.items() if k.upper() in
           {"SYSTEMROOT", "WINDIR", "PATH", "TEMP", "TMP", "USERPROFILE", "PROGRAMFILES"}}
    result = subprocess.run(argv, cwd=folder, env=env, stdin=subprocess.DEVNULL,
                            capture_output=True, timeout=8, text=True, errors="replace",
                            creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
    if result.returncode:
        raise ValueError(result.stderr.strip()[:200] or f"Exit {result.returncode}")
    return result.stdout.strip()[:1000] or "No output"


def run(steps, live, switch):
    folder = Path.cwd()
    lines = [f"Workspace: {folder}"]
    status = "done"
    print("Stage: " + " → ".join(steps), flush=True)
    for i, step in enumerate(steps, 1):
        if switch.stopped:
            status = "stopped"
            break
        print(f"Stage: {i}/{len(steps)} · {step}", flush=True)
        try:
            value = execute(step, folder) if live else "Preview only"
        except (ValueError, OSError, subprocess.TimeoutExpired) as exc:
            value, status = str(exc), "error"
        lines.append(f"{step}: {value}")
    print("SUNTAP_RESULT " + json.dumps(dict(status=status, summary="\n".join(lines), local=True)), flush=True)
    return 0 if status == "done" else 1
