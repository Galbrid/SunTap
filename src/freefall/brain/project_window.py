"""Match desktop tasks to existing top-level windows, including minimized ones."""
import ctypes
import os
import re
from dataclasses import dataclass


def project_title(title):
    return title.strip().lstrip("* ").casefold()


@dataclass(frozen=True)
class Window:
    handle: int
    pid: int
    title: str
    app: str = "Blender"

    def matches(self, saved):
        return (self.handle == saved.get("handle") and self.pid == saved.get("pid")
                and self.app == saved.get("app", "Blender")
                and (self.app != "Blender" or project_title(self.title) == project_title(saved.get("title", ""))))


def choose(windows, saved, foreground):
    if saved:
        return next((w for w in windows if w.matches(saved)), None)
    if len(windows) == 1:
        return windows[0]
    return next((w for w in windows if w.handle == foreground), None)


APPS = {
    "Chrome": ("chrome.exe", r"(?:google )?chrome"),
    "Edge": ("msedge.exe", r"microsoft edge|edge browser|(?:open|use|in|launch) edge"),
    "Firefox": ("firefox.exe", r"(?:mozilla )?firefox"),
    "Brave": ("brave.exe", r"brave(?: browser)?"),
    "Settings": ("systemsettings.exe", r"windows settings|^settings|(?:open|launch|go to|use|in|switch to) (?:the )?settings"),
    "File Explorer": ("explorer.exe", r"(?:file|windows) explorer"),
    "Notepad": ("notepad.exe", r"notepad(?!\+)"),
    "Word": ("winword.exe", r"(?:microsoft|ms) word|(?:in|use|open|launch) word"),
    "Excel": ("excel.exe", r"excel"),
    "PowerPoint": ("powerpnt.exe", r"powerpoint"),
    "WhatsApp": ("whatsapp.root.exe", r"whatsapp"),
    "VS Code": ("code.exe", r"vs ?code|visual studio code"),
    "Calculator": ("calculatorapp.exe", r"calculator"),
    "Paint": ("mspaint.exe", r"(?:open|launch|in|use|ms) paint"),
}
BROWSERS = {"Chrome", "Edge", "Firefox", "Brave"}


def targets(task):
    text = re.split(r'''\b(?:type|write|paste|enter the text)\s+["']''', task, maxsplit=1, flags=re.I)[0]
    if re.search(r"\b(?:new|fresh|another|incognito|private) (?:\w+ )?window\b", text, re.I):
        return []
    matches = []
    for name, (_, pattern) in APPS.items():
        m = re.search(r"\b(?:" + pattern + r")\b", text, re.I)
        if m:
            matches.append((m.start(), name))
    if not any(name in BROWSERS for _,name in matches):
        browser = re.search(r"\b(?:browser|google (?:slides|docs|sheets|drive)|youtube|gmail)\b|https?://",text,re.I)
        if browser:
            matches.append((browser.start(), "Browser"))
    return [name for _,name in sorted(matches)]


def select_app(windows, target, task, saved=None):
    # EnumWindows enumerates in Z order. Titles can change on navigation.
    candidates = [w for w in windows if w.app == target or (target=="Browser" and w.app in BROWSERS)]
    if saved:
        return next((w for w in candidates if w.matches(saved)), None)
    terms = set(re.findall(r"[\w-]{4,}", task.casefold())) - {
        "open","with","from","into","this","that","using","browser","microsoft","google","chrome","window"
    }
    def rank(w):
        words = set(re.findall(r"[\w-]{4,}",w.title.casefold()))
        return (len(terms & words), w.app == "Settings" and w.title == "Settings")
    return max(candidates, key=rank, default=None)


def windows_for(target):
    import win32api
    import win32gui
    import win32process

    found = []
    names = {exe:name for name,(exe,_) in APPS.items()}
    names["blender.exe"] = "Blender"
    names["whatsapp.exe"] = "WhatsApp"
    settings_frames = []

    def visit(hwnd, _):
        try:
            if not win32gui.IsWindowVisible(hwnd) or win32gui.GetWindow(hwnd, 4):
                return
            title = win32gui.GetWindowText(hwnd)
            if not title or (target=="Blender" and not re.search(r"\bBlender\b", title, re.I)):
                return
            _, pid = win32process.GetWindowThreadProcessId(hwnd)
            proc = win32api.OpenProcess(0x1000, False, pid)
            try:
                buf = ctypes.create_unicode_buffer(32768)
                n = ctypes.c_uint(len(buf))
                if not ctypes.windll.kernel32.QueryFullProcessImageNameW(
                    ctypes.c_void_p(int(proc)), 0, buf, ctypes.byref(n)
                ):
                    return
                exe = os.path.basename(buf.value).casefold()
                name = names.get(exe)
                cls = win32gui.GetClassName(hwnd)
                if target=="Settings" and exe=="applicationframehost.exe" and cls=="ApplicationFrameWindow":
                    settings_frames.append(Window(hwnd,pid,title,"Settings"))
                if not name or (name != target and not (target=="Browser" and name in BROWSERS)):
                    return
                if name=="File Explorer" and cls not in {"CabinetWClass","ExploreWClass"}:
                    return
                if name in BROWSERS and re.search(r"\b(?:incognito|inprivate|private browsing)\b",title,re.I):
                    return
                found.append(Window(hwnd,pid,title,name))
            finally:
                proc.Close()
        except win32api.error:
            return

    win32gui.EnumWindows(visit, None)
    if target=="Settings":
        frames = [f for f in settings_frames if any(w.title == f.title for w in found)]
        if frames:
            return frames
    return found


def blender_windows():
    return windows_for("Blender")


def locate(saved):
    import win32gui
    return choose(blender_windows(), saved, win32gui.GetForegroundWindow())


def active(window):
    import win32gui
    import win32process
    try:
        return (win32gui.GetForegroundWindow() == window.handle
                and win32process.GetWindowThreadProcessId(window.handle)[1] == window.pid
                and (window.app != "Blender" or
                     project_title(win32gui.GetWindowText(window.handle)) == project_title(window.title)))
    except win32gui.error:
        return False


def activate(window):
    import win32gui
    try:
        if win32gui.IsIconic(window.handle):
            win32gui.ShowWindow(window.handle, 9)  # SW_RESTORE
        if not active(window):
            win32gui.SetForegroundWindow(window.handle)
    except (win32gui.error, OSError):
        # Windows may reserve foreground activation for the user.
        pass
