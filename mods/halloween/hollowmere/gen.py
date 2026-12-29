"""gen.py: the tables of Hollowmere Manor (VillaSmall/Large/Upper.g.cs and the dictionaries of HollowmereMap.cs, only read) as map files
of Atlas and Rust tables. Run from anywhere: python -I mods/halloween/hollowmere/gen.py [--check]

data/<small|large>[_up].json.gz   the map in the format of Atlas (four variants, the upper floor already merged in)
src/tables.rs                     what the map file has no place for: secret passages, clock, dark rooms, stairs, upper parts of props"""
import gzip, json, re, sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
VILLA = HERE.parents[2] / "cs/UnknownsHalloween/Villa"

# ---------------------------------------------------------------- reading C# literals

TOKEN = re.compile(r'\s+|//[^\n]*|/\*.*?\*/|(?P<str>"(?:[^"\\]|\\.)*")|(?P<num>-?\d+(?:\.\d+)?f?)|(?P<name>[A-Za-z_][A-Za-z_0-9]*(?:\.[A-Za-z_0-9]+)*)|(?P<sym>[\{\}\(\)\[\],=;:<>])', re.S)

def lex(text):
    out, i = [], 0
    while i < len(text):
        m = TOKEN.match(text, i)
        if not m:
            raise SyntaxError(f"at {text[i:i+40]!r}")
        i = m.end()
        kind = m.lastgroup
        if kind == "str":
            out.append(("str", json.loads(m["str"])))
        elif kind == "num":
            s = m["num"].rstrip("f")
            out.append(("num", float(s) if "." in s else int(s)))
        elif kind == "name":
            out.append(("name", m["name"]))
        elif kind == "sym":
            out.append(("sym", m["sym"]))
    return out

class Parser:
    def __init__(self, toks):
        self.t, self.i = toks, 0

    def peek(self, k=0):
        return self.t[self.i + k] if self.i + k < len(self.t) else ("end", None)

    def take(self, sym=None):
        v = self.t[self.i]
        if sym is not None and v != ("sym", sym):
            raise SyntaxError(f"expected {sym}, got {v} at token {self.i}")
        self.i += 1
        return v

    def items(self, close):
        out = []
        while self.peek() != ("sym", close):
            out.append(self.value())
            if self.peek() == ("sym", ","):
                self.take()
        self.take(close)
        return out

    def value(self):
        kind, v = self.peek()
        if kind in ("str", "num"):
            self.take()
            return v
        if (kind, v) == ("sym", "{"):
            self.take()
            return self.items("}")
        if (kind, v) == ("sym", "("):
            self.take()
            return self.items(")")
        if (kind, v) == ("sym", "["):  # [key] = value
            self.take()
            key = self.value()
            self.take("]")
            self.take("=")
            return ("kv", key, self.value())
        if kind == "name":
            self.take()
            if v == "true" or v == "false":
                return v == "true"
            if v == "new":
                # new X(..) / new X[] {..} / new[] {..} / new(..)
                while self.peek()[0] == "name" or self.peek() in (("sym", "["), ("sym", "]"), ("sym", "<"), ("sym", ">"), ("sym", ",")):
                    self.take()
                if self.peek() == ("sym", "("):
                    self.take()
                    args = self.items(")")
                    if self.peek() == ("sym", "{"):
                        self.take()
                        return self.items("}")
                    return args
                self.take("{")
                return self.items("}")
            if self.peek() == ("sym", ":"):  # named argument
                self.take()
                return ("named", v, self.value())
            return v.split(".")[-1]
        raise SyntaxError(f"value expected, got {kind} {v} at token {self.i}")

def members(path):
    """name -> parsed initializer, for every `public static readonly T name = ..;` and `const T a = 1, b = 2;`."""
    toks = lex(path.read_text(encoding="utf-8-sig"))
    out = {}
    i = 0
    while i < len(toks):
        if toks[i] == ("name", "public") and toks[i + 1] in (("name", "static"), ("name", "const")):
            const = toks[i + 1] == ("name", "const")
            j = i + 2
            if toks[j] == ("name", "readonly"):
                j += 1
            # the type ends before the first `name =` at depth 0
            depth = 0
            while True:
                if toks[j][0] == "sym" and toks[j][1] in "(<[":
                    depth += 1
                elif toks[j][0] == "sym" and toks[j][1] in ")>]":
                    depth -= 1
                elif depth == 0 and toks[j][0] == "name" and toks[j + 1] == ("sym", "="):
                    break
                j += 1
            p = Parser(toks)
            p.i = j
            while True:
                name = p.take()[1]
                p.take("=")
                out[name] = p.value()
                if const and p.peek() == ("sym", ","):
                    p.take()
                    continue
                break
            i = p.i
        else:
            i += 1
    return out

def dictionary(entries):
    out = {}
    for e in entries:
        if isinstance(e, tuple) and e[0] == "kv":
            out[e[1]] = e[2]
        else:  # { key, value }
            out[e[0]] = e[1]
    return out

def statement(text, start):
    """The text from `start` to the `;` that ends it."""
    depth, i, quoted = 0, start, False
    while i < len(text):
        c = text[i]
        if quoted:
            quoted = c != '"' or text[i - 1] == "\\"
        elif c == '"':
            quoted = True
        elif c in "{([":
            depth += 1
        elif c in "})]":
            depth -= 1
        elif c == ";" and depth == 0:
            return text[start:i]
        i += 1
    raise SyntaxError("no end")

def method_dictionary(text, name):
    """The pairs of `private static .. name() => new() { .. };` in HollowmereMap.cs."""
    head = re.search(r"static [^\n=]*\b" + name + r"\(\)\s*=>\s*new\(\)\s*", text)
    p = Parser(lex(statement(text, head.end())))
    return dictionary(p.value())

def field_array(text, name):
    head = re.search(r"\b" + name + r"\s*=\s*", text)
    p = Parser(lex(statement(text, head.end())))
    return p.value()

# ---------------------------------------------------------------- the map

S = members(VILLA / "VillaSmall.g.cs")
L = members(VILLA / "VillaLarge.g.cs")
U = members(VILLA / "VillaUpper.g.cs")
MAP = (VILLA / "HollowmereMap.cs").read_text(encoding="utf-8-sig")

PROP = ["kind", "atlas", "x", "y", "w", "h", "worldX", "worldY", "baseY", "footX0", "footX1"]
BLOCK = ["key", "atlas", "x", "y", "w", "h", "pivotX", "pivotY"]

def rec(keys, rows):
    return [dict(zip(keys, r)) for r in rows]

def door(d):
    out = dict(zip(["label", "x", "y", "length", "group"], d[:5]))
    for extra in d[5:]:
        if isinstance(extra, tuple) and extra[0] == "named" and extra[1] == "seeThrough":
            out["seeThrough"] = extra[2]
    return out

def table(rows):
    return {k: v for k, v in dictionary(rows).items()}

def borrowed(name):
    return [{"type": t, "ship": s, "console": c, "room": r} for t, s, c, r in field_array(MAP, name)]

def labels(rows):
    return rec(["x", "y", "halfW", "halfH"], rows)

def task_fx():
    return {
        "PrimeShields": {"kind": "lamps", "art": "task_fx_flame.png", "count": 3, "scale": 0.35, "time": 6, "spread": 0.45, "dy": 1.0},
        "ClearAsteroids": {"kind": "burst", "art": "task_villa_bat.png", "count": 4, "scale": 0.45, "time": 1.4, "spread": 2.0, "dy": 0.7},
        "EmptyGarbage": {"kind": "puff", "art": "task_fx_dust.png", "count": 2, "scale": 0.8, "time": 1.4, "spread": 1.0, "dy": 0.7, "color": "#D9D1C4"},
    }

def hexf(x):
    return int(round(x * 255))

def variant(V, large, upper):
    d = {
        "format": 1, "key": "villa", "displayName": "Hollowmere Manor", "resourcePrefix": "villa",
        "minimapFile": "villa_minimap_large.png" if large else "villa_minimap_small.png",
        "minX": V["MinX"], "minY": V["MinY"], "maxX": V["MaxX"], "maxY": V["MaxY"],
    }
    walls, shadow, opaque = list(V["Walls"]), list(V["ShadowWalls"]), list(V["Opaque"])
    casts, glass = list(V["OpaqueCastsShadow"]), list(V["Glass"])
    rooms, halls = list(V["Rooms"]), list(V["Hallways"])
    tiles, props = list(V["FloorTiles"]), [list(p) for p in V["Props"]]
    sprites = list(V["ConsoleSprites"])
    consoles = table(V["Consoles"])
    foreign = borrowed("BorrowedLarge" if large else "BorrowedSmall")
    vents = table(V["Vents"])
    networks = V["VentNetworks"]
    cameras = [list(c) for c in V["Cameras"]]
    map_labels = V["MapLabels"]
    tops = table(V["PropTops"])
    nofade = []
    views = [[0, -1.0], [1.0, -13.0], [28.0, -6.0], [17.0, -15.0], [28.0, 7.0]] if large else [[0, -1.0], [0, 11.0], [-12.0, -2.5], [13.0, -1.5], [-4.0, -8.8]]
    if upper:
        size = "Large" if large else "Small"
        drop_o, drop_g = set(U[size + "DropOpaque"]), set(U[size + "DropGlass"])
        cast_of = [casts[i] if i < len(casts) else True for i in range(len(opaque))]
        opaque = [o for i, o in enumerate(opaque) if i not in drop_o] + list(U["Opaque"])
        casts = [c for i, c in enumerate(cast_of) if i not in drop_o] + list(U["OpaqueCastsShadow"])
        glass = [g for i, g in enumerate(glass) if i not in drop_g] + list(U["Glass"])
        walls += U["Walls"]
        shadow += U["ShadowWalls"]
        rooms += U["Rooms"]
        halls += U["Hallways"]
        tiles += U["FloorTiles"]
        sperre, treppe = U[size + "SperreProp"], U[size + "TreppeProp"]
        if 0 <= sperre < len(props):
            props[sperre] = list(U["ReplaceProp"])
        if 0 <= treppe < len(props):
            props[treppe][8] = U["FreitreppeBaseY"]
        ground = len(props)
        props += [list(p) for p in U["Props"]]
        tops.pop(sperre, None)
        for k, v in table(U["PropTops"]).items():
            tops[ground + k] = v
        nofade = list(U["NoFadeKinds"])
        up = U[size + "ConsoleSprites"]
        keys = {s[0] for s in up}
        sprites = [s for s in sprites if s[0] not in keys] + list(up)
        consoles.update(table(U["Consoles"]))
        foreign += borrowed("BorrowedUpper")
        vents.update(table(U[size + "Vents"]))
        networks = U[size + "VentNetworks"]
        ci = U[size + "CameraIndex"]
        if 0 <= ci < len(cameras):
            cameras[ci] = list(U[size + "CameraPos"])
        d["minX"], d["minY"], d["maxX"], d["maxY"] = (U[size + n] for n in ("MinX", "MinY", "MaxX", "MaxY"))
        map_labels = U[size + "MapLabels"]
        d["minimapFile"] = "villa_minimap_large_up.png" if large else "villa_minimap_small_up.png"
        views.append([0, 22.0])
    d.update({
        "walls": walls, "shadowWalls": shadow, "opaque": opaque, "opaqueCastsShadow": casts, "glass": glass, "hallways": halls,
        "rooms": [{"key": r[0], "name": r[1], "room": r[2], "area": r[3]} for r in rooms],
        "floorPixelsPerMeter": V["FloorPixelsPerMeter"], "floorTiles": rec(["index", "x", "y", "w", "h"], tiles),
        "propPixelsPerMeter": V["PropPixelsPerMeter"], "props": rec(PROP, props),
        "consoleSprites": rec(BLOCK, sprites), "noFadeKinds": nofade, "consoles": consoles, "foreignTasks": foreign,
        "emergencyButton": V["EmergencyButton"], "surveillanceConsole": V["SurveillanceConsole"], "adminTable": V["AdminTable"],
        "freeplayLaptop": V["FreeplayLaptop"], "spawn": V["Spawn"], "spawnRadius": V["SpawnRadius"],
        "vents": {str(k): v for k, v in vents.items()}, "ventNetworks": networks,
        "verticalDoors": [door(x) for x in V["VerticalDoors"]], "horizontalDoors": [door(x) for x in V["HorizontalDoors"]],
        "cameras": cameras, "mapButtons": {str(k): v for k, v in table(V["MapButtons"]).items()}, "mapLabels": labels(map_labels),
        "cameraColor": [0x16 / 255, 0x10 / 255, 0x14 / 255],
        "taskNames": {k: v for k, v in method_dictionary(MAP, "TaskNames").items()},
        "customTasks": method_dictionary(MAP, "CustomTasks"),
        "taskArt": method_dictionary(MAP, "TaskArt"), "taskText": method_dictionary(MAP, "TaskText"), "taskFx": task_fx(),
    })
    return d, tops

# ---------------------------------------------------------------- Rust tables

def f(v):
    return repr(round(float(v), 4))

def rs_v(p):
    return f"v2({f(p[0])}, {f(p[1])})"

def rs_str(s):
    return json.dumps(s, ensure_ascii=False)

def rust_tables(tops):
    out = ["//! Generated by gen.py from the C# tables: what the map files have no place for. Do not edit.", "#![cfg_attr(rustfmt, rustfmt_skip)]",
           "use il2::prelude::*;", "",
           "pub struct Secret { pub key: &'static str, pub prop: &'static str, pub entry: Vector2, pub exit: Vector2, pub both: bool }",
           "pub struct Stair { pub key: &'static str, pub x: (f32, f32), pub down_trigger: f32, pub down_arrive: f32, pub up_trigger: f32, pub up_arrive: f32, pub top: (f32, f32) }", ""]
    for name, V in (("SMALL", S), ("LARGE", L)):
        out.append(f"pub const SECRETS_{name}: &[Secret] = &[")
        for key, prop, entry, exit_, both in V["Secrets"]:
            out.append(f"    Secret {{ key: {rs_str(key)}, prop: {rs_str(prop)}, entry: {rs_v(entry)}, exit: {rs_v(exit_)}, both: {str(both).lower()} }},")
        out.append("];")
        out.append(f"pub const DARK_{name}: &[&str] = &[{', '.join(rs_str(s) for s in V['DarkRooms'])}];")
    out.append(f"pub const DARK_UPPER: &[&str] = &[{', '.join(rs_str(s) for s in U['DarkRooms'])}];")
    out.append("pub const STAIRS: &[Stair] = &[")
    for key, x0, x1, dt, da, ut, ua, t0, t1 in U["Stairs"]:
        out.append(f"    Stair {{ key: {rs_str(key)}, x: ({f(x0)}, {f(x1)}), down_trigger: {f(dt)}, down_arrive: {f(da)}, up_trigger: {f(ut)}, up_arrive: {f(ua)}, top: ({f(t0)}, {f(t1)}) }},")
    out.append("];")
    for name, t in tops.items():
        out.append(f"pub const TOPS_{name.upper()}: &[(usize, f32)] = &[{', '.join(f'({k}, {f(v)})' for k, v in sorted(t.items()))}];")
    return "\n".join(out) + "\n"

def check(name, d, V, upper):
    """Counts and a few numbers against the C# tables, so a wrong reader shows."""
    large = name.startswith("large")
    size = "Large" if large else "Small"
    n_extra = lambda k: len(U[k]) if upper else 0
    want = {
        "walls": len(V["Walls"]) + n_extra("Walls"), "shadowWalls": len(V["ShadowWalls"]) + n_extra("ShadowWalls"),
        "opaque": len(V["Opaque"]) + (len(U["Opaque"]) - len(U[size + "DropOpaque"]) if upper else 0),
        "glass": len(V["Glass"]) + (len(U["Glass"]) - len(U[size + "DropGlass"]) if upper else 0),
        "rooms": len(V["Rooms"]) + n_extra("Rooms"), "hallways": len(V["Hallways"]) + n_extra("Hallways"),
        "floorTiles": len(V["FloorTiles"]) + n_extra("FloorTiles"), "props": len(V["Props"]) + n_extra("Props"),
        "mapLabels": len(U[size + "MapLabels"] if upper else V["MapLabels"]),
    }
    for k, v in want.items():
        assert len(d[k]) == v, f"{name}: {k} has {len(d[k])}, C# {v}"
    assert len(d["opaqueCastsShadow"]) == len(d["opaque"]), f"{name}: casts"
    # every number of the C# text for the walls of the ground floor, one by one
    text = (VILLA / f"Villa{size}.g.cs").read_text(encoding="utf-8-sig")
    block = text[text.index("Walls ="):text.index("ShadowWalls =")]
    numbers = [float(a) for a in re.findall(r"-?\d+\.\d+(?=f)", block)]
    ours = [float(c) for poly in d["walls"][:len(V["Walls"])] for p in poly for c in p]
    assert numbers == ours, f"{name}: walls differ ({len(numbers)} / {len(ours)})"
    props = text[text.index("Props ="):text.index("PropTops")]
    rows = re.findall(r'\("([^"]+)", (\d+), (\d+), (\d+), (\d+), (\d+), (-?[\d.]+)f, (-?[\d.]+)f, (-?[\d.]+)f, (-?[\d.]+)f, (-?[\d.]+)f\)', props)
    assert len(rows) == len(V["Props"]), f"{name}: prop rows {len(rows)} {len(V['Props'])}"
    for i, r in enumerate(rows):
        p = d["props"][i]
        if upper and i in (U[size + "SperreProp"], U[size + "TreppeProp"]):
            continue
        got = [p[k] for k in PROP]
        exp = [r[0]] + [int(x) for x in r[1:6]] + [float(x) for x in r[6:]]
        assert got == exp, f"{name}: prop {i} {got} != {exp}"
    consoles = text[text.index("Consoles = new()"):text.index("EmergencyButton")]
    pairs = re.findall(r'\["([^"]+)"\] = new\((-?[\d.]+)f, (-?[\d.]+)f\)', consoles)
    for k, x, y in pairs:
        if upper and k in table(U["Consoles"]):
            continue
        assert d["consoles"][k] == [float(x), float(y)], f"{name}: console {k}"
    return len(numbers) + len(rows) * 11 + len(pairs) * 2

def main():
    data = HERE / "data"
    data.mkdir(exist_ok=True)
    tops, checked = {}, 0
    for name, V, large, upper in (("small", S, False, False), ("large", L, True, False), ("small_up", S, False, True), ("large_up", L, True, True)):
        d, t = variant(V, large, upper)
        checked += check(name, d, V, upper)
        tops[name] = t
        text = json.dumps(d, ensure_ascii=False, separators=(",", ":"))
        (data / f"{name}.json.gz").write_bytes(gzip.compress(text.encode(), 9, mtime=0))
        print(f"{name:9} {len(text) // 1024:4} KB, {(data / f'{name}.json.gz').stat().st_size // 1024} KB packed, {len(d['props'])} props, {len(d['consoles'])} consoles, {len(d['tops'] if 'tops' in d else t)} tops")
    (HERE / "src/tables.rs").write_text(rust_tables(tops), encoding="utf-8", newline="\n")
    print(f"checked {checked} numbers against the C# text")

if __name__ == "__main__":
    main()
