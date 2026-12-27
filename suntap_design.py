"""SunTap design tools. Only numeric geometry crosses the model/export boundary."""
import json
import math
import asyncio
import re
from xml.etree import ElementTree as ET

from connection import complete


def route(task):
    text = " ".join(task.lower().split()).rstrip(".!")
    if not re.match(r"^(?:please )?(?:create|draw|design|make|model|build) ", text):
        return None
    if re.search(r"\b(existing|current|my|edit|replace|open|animate|send|upload|without saving)\b", text):
        return None
    if re.search(r"\b(?:in|using|with) blender$", text):
        return "blend"
    if re.search(r"\b(?:in|using|with) (?:autocad|sketchup|figma|revit|photoshop|paint|chrome)\b", text):
        return None
    if re.search(r"\b(?:as (?:an? )?svg|floor ?plan|floor layout)\b", text):
        return "svg"
    if re.search(r"\b(?:arch|table)$", text) and ("3d " in text or text.endswith(" arch")):
        return "obj"
    if re.search(r"\b(?:as (?:an? )?obj|3d (?:model|arch|house|table|chair|building|bridge|vase|car))\b", text):
        return "obj"
    return None


def preset(task):
    text = " ".join(task.lower().split()).rstrip(".!")
    match = re.fullmatch(
        r"(?:please )?(?:design|draw|create|build|make|model) (?:a |an )?(?:3d )?"
        r"(?:(\d+(?:\.\d+)?)\s*m?\s*[x×]\s*(\d+(?:\.\d+)?)\s*m? )?"
        r"(arch|table|floor ?plan)(?: in blender| as obj| as svg)?", text)
    if not match:
        return None
    w, h, item = match.groups()
    defaults = {"arch": (4, 5), "table": (1.6, .8)}
    x, y = (float(w), float(h)) if w else defaults.get(item, (10, 8))
    if not (.3 <= min(x,y) and max(x,y) <= 500):
        raise ValueError("Use dimensions between 0.3 and 500 metres.")
    if item == "arch":
        r = min(x/2, y*.74)
        t = r*.22
        pieces = [["box", sign*(x/2-t/2), 0, (y-r)/2, t, t*1.6, y-r, 0, "cfad82"]
                  for sign in (-1,1)]
        # Elliptical arch formed from individually editable wedge blocks.
        for i in range(32):
            pieces.append(["wedge", 0, 0, y-r, x, t*1.6, r, i, "ecd5b4" if i%2 else "dfc29b"])
        return pieces
    if item == "table":
        return [["box", 0,0,.72,x,y,.06,0,"b77846"]] + [
            ["box", sx*x*.39,sy*y*.39,.345,.06,.06,.69,0,"27343a"]
            for sx in (-1,1) for sy in (-1,1)]
    return [["rect",0,0,x,y,"f6f2e9",""], ["rect",0,0,x*.6,y,"e2eeeb","Living"],
            ["rect",x*.6,0,x*.4,y*.55,"f6ebd3","Bedroom"],
            ["rect",x*.6,y*.55,x*.4,y*.45,"e8edf3","Kitchen"]]


def plan(task, kind, model):
    schema = (
        '["rect" or "ellipse",left,top,width,height,"rrggbb","label"] in metres, '
        'y down. Use adjacent non-overlapping rooms with labels for concept plans.'
        if kind == "svg" else
        '["box" or "cylinder",cx,cy,cz,width,depth,height,yawDegrees,"rrggbb"] '
        'in metres. Z up, centred primitives, cylinders vertical. Ground z=0. '
        'Assemble coherent detailed geometry with supports, contrasting materials and accents.'
    )
    prompt = ("Return only a JSON array of 1-200 parts. Each part is an array " + schema +
              " Use six hex digits without #. If unsupported return []. Design request: " + task)
    try:
        raw = asyncio.run(complete(model, prompt))
        return json.loads(raw.removeprefix("```json").removeprefix("```").removesuffix("```"))
    except (TypeError, ValueError):
        raise RuntimeError("No usable design received. Try a simpler description.") from None


def validate(parts, kind, local=False):
    if not isinstance(parts, list) or not 1 <= len(parts) <= 200:
        raise ValueError("No supported geometry for this request.")
    flat = kind == "svg"
    shapes = ["rect","ellipse"] if flat else ["box","cylinder"] + (["wedge"] if local else [])
    for p in parts:
        if not isinstance(p,list) or len(p) != (7 if flat else 9) or p[0] not in shapes:
            raise ValueError("Unsupported design part.")
        if not all(type(v) in (float,int) and -10000 <= v <= 10000 for v in p[1:5 if flat else 8]):
            raise ValueError("Invalid coordinates.")
        if min(p[3:5] if flat else p[4:7]) < .0001:
            raise ValueError("Invalid design size.")
        color = p[5 if flat else 8]
        if not isinstance(color,str) or not re.fullmatch("[a-fA-F0-9]{6}",color):
            raise ValueError("Invalid design colour.")
        if flat and (not isinstance(p[6],str) or len(p[6]) > 80 or not all(c.isprintable() for c in p[6])):
            raise ValueError("Invalid design label.")


def svg(parts, folder):
    x, y = min(p[1] for p in parts), min(p[2] for p in parts)
    w = max(p[1]+p[3] for p in parts)-x
    h = max(p[2]+p[4] for p in parts)-y
    unit = max(w,h)/100
    root = ET.Element("svg", xmlns="http://www.w3.org/2000/svg", width="1200",
                      height=str(round(1200*h/w,2)), viewBox=f"{x-unit} {y-unit} {w+2*unit} {h+2*unit}")
    for shape,a,b,c,d,color,label in parts:
        cx,cy = str(a+c/2),str(b+d/2)
        attrs = (dict(x=str(a),y=str(b),width=str(c),height=str(d)) if shape=="rect"
                 else dict(cx=cx,cy=cy,rx=str(c/2),ry=str(d/2)))
        ET.SubElement(root, shape, attrs, fill="#"+color, stroke="#243943", **{"stroke-width":str(unit*.4)})
        if label:
            ET.SubElement(root,"text",x=cx,y=cy,fill="#192e38",
                          **{"text-anchor":"middle","dominant-baseline":"middle","font-family":"Arial",
                             "font-size":str(min(unit*2.5,c*1.4/len(label),d*.4))}).text = label
    target = folder / "Concept.svg"
    ET.ElementTree(root).write(target, encoding="utf-8")
    return target


def obj(parts, folder):
    lines = ["mtllib Design.mtl"]
    materials = {}
    start = 1
    for index,(shape,x,y,z,w,d,h,yaw,color) in enumerate(parts):
        materials[color] = " ".join(str(v/255) for v in bytes.fromhex(color))
        lines.extend([f"o {shape}_{index}", "usemtl m"+color])
        if shape == "wedge":
            a,b = yaw*math.pi/32,(yaw+1)*math.pi/32
            ring = [((w/2-t)*math.cos(k), (h-t)*math.sin(k))
                    for t,k in [(0,a),(0,b),(.22*h,b),(.22*h,a)]]
            points = [(x+i,y+j,z+k) for j in (d/2,-d/2) for i,k in ring]
        else:
            ring = ([(-1,-1),(1,-1),(1,1),(-1,1)] if shape=="box" else
                    [(math.cos(i*math.pi/24),math.sin(i*math.pi/24)) for i in range(48)])
            c,s = math.cos(math.radians(yaw)),math.sin(math.radians(yaw))
            points = [(x+(i*w*c-j*d*s)/2,y+(i*w*s+j*d*c)/2,z+k)
                      for k in (-h/2,h/2) for i,j in ring]
        lines.extend(f"v {a:.8f} {b:.8f} {c:.8f}" for a,b,c in points)
        n = len(ring)
        faces = [range(n-1,-1,-1), range(n,2*n)]
        for i in range(n):
            j = (i+1)%n
            faces.append((i,j,j+n,i+n))
        lines.extend("f "+" ".join(str(start+i) for i in face) for face in faces)
        start += 2*n
    (folder/"Design.mtl").write_text("".join(f"newmtl m{k}\nKd {v}\n\n" for k,v in materials.items()))
    target = folder/"Design.obj"
    target.write_text("\n".join(lines)+"\n")
    return target


def design(task, kind, model, folder, switch):
    parts = preset(task)
    if parts and (parts[0][0] == "rect") != (kind == "svg"):
        parts = None
    local = parts is not None
    if not local:
        print("Design: Planning geometry with the selected model", flush=True)
        parts = plan(task, kind, model)
    if switch.stopped:
        raise RuntimeError("Stopped")
    validate(parts, kind, local)
    print(f"Design: Building {len(parts)} parts locally", flush=True)
    return (svg if kind == "svg" else obj)(parts, folder)
