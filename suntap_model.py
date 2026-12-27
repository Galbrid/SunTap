"""Local desktop shortcuts for explicit requests for new Blender assets."""
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
import time

from freefall.telemetry import SessionClock, Telemetry


def wants_cup(task):
    text = " ".join(task.lower().split()).rstrip(".!")
    return bool(re.fullmatch(
        r"(?:please )?(?:(?:open |in )?blender[, ]+(?:and )?)?"
        r"(?:create|design|make|model|build) (?:me )?(?:a )?(?:new )?(?:3d )?"
        r"(?:coffee[ -]?)?(?:cup|mug)(?: model)?(?: (?:in|using|with) blender)?",
        text,
    ) and ("blender" in text or "3d " in text))


def generate(switch, folder, source=None, visible=False):
    base = Path(os.environ.get("ProgramFiles", "C:/Program Files")) / "Blender Foundation"
    exe = next(iter(sorted(base.glob("Blender */blender.exe"), reverse=True)), None) or shutil.which("blender")
    if not exe:
        raise FileNotFoundError("Blender was not found. Add blender.exe to PATH.")
    target = folder / ("Design.blend" if source else "Coffee Cup.blend")
    env = {k:v for k,v in os.environ.items() if k.upper() in {
        "SYSTEMROOT","WINDIR","TEMP","TMP","PATH","APPDATA","LOCALAPPDATA",
        "USERPROFILE","PROGRAMFILES","PROGRAMDATA","NUMBER_OF_PROCESSORS"}}
    args = [exe, *([] if visible else ["-b"]), "--factory-startup", "--disable-autoexec",
            "--python-exit-code", "1", "-P", Path(__file__).with_name("suntap_import.py").resolve(), "--", target]
    if source:
        args.append(source)
    print("Design: Building locally in Blender", flush=True)
    if visible:
        child = subprocess.Popen(args, env=env, stdin=subprocess.DEVNULL,
                                 stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                                 creationflags=subprocess.CREATE_NO_WINDOW)
        deadline = time.monotonic() + 90
        last = ""
        while not (folder/"done").exists():
            if switch.stopped or time.monotonic() > deadline:
                (folder/"cancel").touch()
                raise RuntimeError("Blender build interrupted.")
            if (folder/"failed").exists() or child.poll() is not None:
                raise RuntimeError("Blender closed or the build was interrupted.")
            try:
                label = (folder/"progress").read_text()
                if label and label != last:
                    print("Design:", label, flush=True)
                    last = label
            except OSError:
                pass
            time.sleep(.1)
        if not target.is_file() or target.stat().st_size < 1024:
            raise RuntimeError("No Blender file was saved.")
        for name in ("progress", "done"):
            (folder/name).unlink(missing_ok=True)
        return target
    with subprocess.Popen(args, env=env, stdin=subprocess.DEVNULL,
                          creationflags=subprocess.CREATE_NO_WINDOW) as child:
        deadline = time.monotonic() + 90
        while child.poll() is None:
            if switch.stopped or time.monotonic() > deadline:
                child.kill()
                raise RuntimeError("Blender exceeded 90 seconds.")
            time.sleep(.1)
        if child.returncode or not target.is_file() or target.stat().st_size < 1024:
            raise RuntimeError("Blender could not save the model. Check Activity.")
    return target


def build_design(task, switch, kind, model):
    from suntap_design import design
    log = Telemetry("runs", SessionClock())
    log.event("session", live=True, provider="suntap:" + kind)
    log.event("suntap_task", task=task)
    result = dict(status="error", log=str(log.path), summary="", error=None)
    try:
        root = Path.cwd() / "SunTap Models"
        root.mkdir(exist_ok=True)
        folder = Path(tempfile.mkdtemp(dir=root, prefix=kind + "-"))
        visible = kind in ("cup", "blend") and os.environ.get("SUNTAP_DESKTOP") == "1"
        if kind == "cup":
            target = generate(switch, folder, visible=visible)
        else:
            target = design(task, kind, model, folder, switch)
            if kind == "blend":
                target = generate(switch, folder, target, visible=visible)
        result.update(status="done", summary=f"{target.name} saved in SunTap Models.", file=str(target))
        print(target, flush=True)
        if not visible and not switch.stopped and os.environ.get("SUNTAP_DESKTOP") == "1":
            try:
                subprocess.Popen(["explorer.exe", "/select,", str(target)], stdin=subprocess.DEVNULL,
                                 stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            except OSError:
                pass  # The saved model remains accessible via Activity.
    except (OSError, RuntimeError, ValueError) as exc:
        result.update(error=str(exc))
    if switch.stopped:
        result.update(status="stopped", error="Stopped from SunTap")
    log.event("run_done", **result)
    log.close()
    print("SUNTAP_RESULT " + json.dumps(result), flush=True)
    return 0 if result["status"] == "done" else 1
