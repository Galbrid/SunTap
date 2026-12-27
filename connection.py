"""Use the same streaming adapters for setup, desktop control and designs."""
import asyncio
import io
import os
import re
import secrets
import sys

from freefall.providers import Frame, Message, get_provider


async def complete(model, prompt, probe=False):
    provider = get_provider(os.environ["SUNTAP_VENDOR"] + ":" + model)
    images = []
    if probe:
        from PIL import Image
        buffer = io.BytesIO()
        color = secrets.choice(["blue", "red", "green", "yellow"])
        Image.new("RGB", (128, 128), color).save(buffer, "JPEG")
        images.append(Frame(buffer.getvalue(), 128, 128, 0))
    chunks = provider.stream([Message("user", prompt)], images=images, max_tokens=256 if probe else 4096)
    text = "".join([str(chunk) async for chunk in chunks]).strip()
    if not text:
        raise ValueError("Empty response")
    if probe and not re.search(rf"\b{color}\b", text, re.I):
        raise ValueError("Image check failed")
    return text


if __name__ == "__main__":
    try:
        asyncio.run(complete(sys.argv[1], "Name this color in one word.", True))
        print("connected")
    except Exception as exc:
        status = getattr(exc, "status", None)
        if status and os.environ.get("SUNTAP_VENDOR") == "gemini":
            detail = str(exc).replace(os.environ.get("GEMINI_API_KEY") or "\0", "[removed]")
            print(" ".join(detail.split())[:280])
        else:
            print(status or "failed")
        sys.exit(1)
