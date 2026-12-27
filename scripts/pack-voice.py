"""Assemble the local Kokoro pack. Run from the repo in an x64 MSVC shell."""
import os, subprocess, sys, tarfile, urllib.request, zipfile, hashlib
from pathlib import Path

target = Path("target")
target.mkdir(exist_ok=True)
base = Path(os.getenv("SUNTAP_VOICE_SOURCE", target / "voice-source")).resolve()
model = base / ".suntap-data/kokoro-int8-en-v0_19"
site = base / ".venv/Lib/site-packages"
sherpa = site / "sherpa_onnx"

# Existing installations can supply these inputs for an offline build.
if "SUNTAP_VOICE_SOURCE" not in os.environ:
    if not (sherpa / "lib/sherpa-onnx-c-api.lib").is_file():
        subprocess.run([sys.executable, "-m", "pip", "install", "--only-binary=:all:",
                        "--target", str(site), "sherpa-onnx==1.12.40"], check=True)
    if not (model / "model.int8.onnx").is_file():
        archive = target / "kokoro-int8-en-v0_19.tar.bz2"
        url = "https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/" + archive.name
        urllib.request.urlretrieve(url, archive)
        with archive.open("rb") as f:
            digest = hashlib.file_digest(f, "sha256").hexdigest()
        if digest != "c9f0dd393615805b0bab050c340834d5e684e732aec91c0e860cd30e982c08bd":
            raise RuntimeError("Kokoro archive integrity check failed")
        with tarfile.open(archive, "r:bz2") as tar:
            tar.extractall(model.parent, filter="data")

out = target/'narrator.exe'
subprocess.run(["cl.exe","/nologo","/std:c++17","/MT","/EHsc","/O2","/I"+str(sherpa/'include'),
    'scripts/narrator.cpp','/Fotarget/narrator.obj','/Fe'+str(out),str(sherpa/'lib/sherpa-onnx-c-api.lib'),
    'winmm.lib','/link','/Brepro'],check=True)
with zipfile.ZipFile(target/'narrator.zip','w',compression=zipfile.ZIP_DEFLATED,compresslevel=2) as z:
    for p in [out,sherpa/'lib/sherpa-onnx-c-api.dll',sherpa/'lib/onnxruntime.dll']:
        z.write(p,p.name)
    z.write(site/'sherpa_onnx-1.12.40.dist-info/LICENSE','sherpa-license.txt')
    for name in ('model.int8.onnx','voices.bin','tokens.txt','LICENSE','README.md'):
        z.write(model/name,name)
    for f in sorted((model/'espeak-ng-data').rglob('*')):
        if f.is_file(): z.write(f,f.relative_to(model))
digest = hashlib.sha256((target/'narrator.zip').read_bytes()).hexdigest()
(target/'narrator.sha256').write_text(digest,encoding="ascii")
print(digest)
