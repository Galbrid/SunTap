"""SunTap's console-free bridge to the installed Freefall engine."""
import asyncio
import base64
import ctypes
import os
import sys
import threading

from freefall import cli, safety
from freefall.safety.gate import describe_command


async def approve(command, verdict):
    text = f"{describe_command(command)}\n\n{verdict.reason}\n\nAllow this action?"
    return await asyncio.to_thread(ctypes.windll.user32.MessageBoxW, None, text,
                                   "SunTap · Review action", 0x40134) == 6


def main():
    local_task = None
    steps_local = []
    if sys.argv[1:2] == ["--suntap-desktop"]:
        _, _, mode, model, steps, encoded = sys.argv
        task = base64.b64decode(encoded, validate=True).decode("utf-8")
        from local_steps import plan, run
        if not os.getenv("SUNTAP_RESUME_NOTES") and os.getenv("SUNTAP_ANSWERS","[]") == "[]":
            steps_local = plan(task)
        sys.argv[1:] = ["run", "--config", "suntap.toml", "--provider", os.environ["SUNTAP_VENDOR"] + ":" + model, "--decider", "local",
                        "--max-turns", steps, "--screen-step", "--text=" + task]
        if mode == "live":
            from suntap_model import wants_cup
            from suntap_design import route
            local_task = "cup" if wants_cup(task) else route(task)
            os.environ["SUNTAP_WINDOWS_CHAT"] = "1"
            os.environ["SUNTAP_AUTO_RECOVER"] = "1"
            sys.argv.extend(["--live", "--yes-live", "--no-confirm"])
            # The engine may still require review for closing an app. Decline
            # those exceptions without opening a modal or blocking the run.
            async def decline(command, verdict):
                print("Skipped protected action:", verdict.reason, flush=True)
                return False
            safety.terminal_confirm = decline
    else:
        safety.terminal_confirm = approve
    switch = safety.KillSwitch()
    safety.KillSwitch = lambda: switch
    def watch():
        if os.read(sys.stdin.fileno(), 32).strip() == b"stop":
            switch.trigger("Stopped from SunTap")
    threading.Thread(target=watch, daemon=True).start()
    if steps_local:
        return run(steps_local, mode == "live", switch)
    if local_task:
        from suntap_model import build_design
        return build_design(task, switch, local_task, model)
    return cli.main(sys.argv[1:])


if __name__ == "__main__":
    sys.exit(main())
