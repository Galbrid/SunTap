import base64
import io
import os
import sys
import wave

import httpx



def speak(text):
    key = os.environ["GEMINI_API_KEY"]
    payload = {"contents": [{"parts": [{"text": "Read aloud in a warm, concise voice: " + text}]}],
               "generationConfig": {"responseModalities": ["AUDIO"], "speechConfig": {
                   "voiceConfig": {"prebuiltVoiceConfig": {"voiceName": "Kore"}}}}}
    response = httpx.post("https://generativelanguage.googleapis.com/v1beta/models/"
                          "gemini-2.5-flash-preview-tts:generateContent", json=payload,
                          headers={"x-goog-api-key": key}, timeout=10)
    response.raise_for_status()
    audio = response.json()["candidates"][0]["content"]["parts"][0]["inlineData"]
    data = io.BytesIO()
    with wave.open(data, "wb") as out:
        out.setparams((1, 2, 24000, 0, "NONE", ""))
        out.writeframes(base64.b64decode(audio["data"]))
    return data.getvalue()


def windows_voice(text):
    import win32com.client
    voice = win32com.client.Dispatch("SAPI.SpVoice")
    stream = win32com.client.Dispatch("SAPI.SpMemoryStream")
    fmt = stream.Format
    fmt.Type = 22  # SAFT22kHz16BitMono
    stream.Format = fmt
    voice.AudioOutputStream = stream
    voice.Speak(text, 16)  # Always treat the supplied words as plain text.
    data = io.BytesIO()
    with wave.open(data, "wb") as out:
        out.setparams((1, 2, 22050, 0, "NONE", ""))
        out.writeframes(bytes(stream.GetData()))
    return data.getvalue()


if __name__ == "__main__":
    message = sys.stdin.read().strip()[:400]
    try:
        wav = windows_voice(message) if "--local" in sys.argv else speak(message)
    except (httpx.HTTPError, KeyError, IndexError, ValueError, RuntimeError):
        wav = windows_voice(message)
    sys.stdout.buffer.write(wav)
