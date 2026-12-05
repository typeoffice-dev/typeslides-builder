"""Small binary glTF 2.0 models for the 3D model probe: flat-shaded boxes with one PBR material
per face colour, optionally a texture, and optionally a rotation animation; smooth spheres."""

import json
import struct
import zlib

FACES = [  # normal, four corners counter-clockwise seen from outside
    ((1, 0, 0), [(1, -1, -1), (1, 1, -1), (1, 1, 1), (1, -1, 1)]),
    ((-1, 0, 0), [(-1, -1, 1), (-1, 1, 1), (-1, 1, -1), (-1, -1, -1)]),
    ((0, 1, 0), [(-1, 1, -1), (-1, 1, 1), (1, 1, 1), (1, 1, -1)]),
    ((0, -1, 0), [(-1, -1, 1), (-1, -1, -1), (1, -1, -1), (1, -1, 1)]),
    ((0, 0, 1), [(-1, -1, 1), (1, -1, 1), (1, 1, 1), (-1, 1, 1)]),
    ((0, 0, -1), [(1, -1, -1), (-1, -1, -1), (-1, 1, -1), (1, 1, -1)]),
]


def _png(w, h, rgb_rows):
    raw = b"".join(b"\x00" + bytes(row) for row in rgb_rows)

    def chunk(kind, data):
        c = kind + data
        return struct.pack(">I", len(data)) + c + struct.pack(">I", zlib.crc32(c) & 0xFFFFFFFF)

    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(raw)) + chunk(b"IEND", b""))


def checker(n=8, size=64):
    rows = []
    for y in range(size):
        row = []
        for x in range(size):
            on = (x * n // size + y * n // size) % 2
            row += [230, 60, 40] if on else [250, 250, 250]
        rows.append(row)
    return _png(size, size, rows)


def box(size=(1, 1, 1), colours=None, metallic=0.0, roughness=0.5, texture=False, spin=None, spin_from=0):
    """A box `size` metres across. `colours` gives one RGBA per face (FACES order) or one for
    all; `texture` maps a checkerboard over every face; `spin` is (seconds, axis) of a full turn
    played as a linear rotation animation, starting `spin_from` quarter turns from the rest pose."""
    colours = colours or [(0.8, 0.8, 0.8, 1.0)]
    per_face = len(colours) == len(FACES)
    sx, sy, sz = (s / 2 for s in size)
    bins = bytearray()
    views, accessors, prims, materials = [], [], [], []

    def add(data, target=None):
        while len(bins) % 4:
            bins.append(0)
        off = len(bins)
        bins.extend(data)
        v = {"buffer": 0, "byteOffset": off, "byteLength": len(data)}
        if target:
            v["target"] = target
        views.append(v)
        return len(views) - 1

    groups = [[i] for i in range(6)] if per_face else [list(range(6))]
    for gi, faces in enumerate(groups):
        pos, nor, uv, idx = [], [], [], []
        for f in faces:
            n, quad = FACES[f]
            base = len(pos)
            for (x, y, z), (u, v) in zip(quad, [(0, 1), (1, 1), (1, 0), (0, 0)]):
                pos.append((x * sx, y * sy, z * sz))
                nor.append(n)
                uv.append((u, v))
            idx += [base, base + 1, base + 2, base, base + 2, base + 3]
        pv = add(b"".join(struct.pack("<3f", *p) for p in pos), 34962)
        lo = [min(p[k] for p in pos) for k in range(3)]
        hi = [max(p[k] for p in pos) for k in range(3)]
        accessors.append({"bufferView": pv, "componentType": 5126, "count": len(pos), "type": "VEC3",
                          "min": lo, "max": hi})
        pa = len(accessors) - 1
        nv = add(b"".join(struct.pack("<3f", *n) for n in nor), 34962)
        accessors.append({"bufferView": nv, "componentType": 5126, "count": len(nor), "type": "VEC3"})
        na = len(accessors) - 1
        attrs = {"POSITION": pa, "NORMAL": na}
        if texture:
            tv = add(b"".join(struct.pack("<2f", *t) for t in uv), 34962)
            accessors.append({"bufferView": tv, "componentType": 5126, "count": len(uv), "type": "VEC2"})
            attrs["TEXCOORD_0"] = len(accessors) - 1
        iv = add(b"".join(struct.pack("<H", i) for i in idx), 34963)
        accessors.append({"bufferView": iv, "componentType": 5123, "count": len(idx), "type": "SCALAR"})
        mat = {"pbrMetallicRoughness": {"baseColorFactor": list(colours[gi if per_face else 0]),
                                        "metallicFactor": metallic, "roughnessFactor": roughness}}
        if texture:
            mat["pbrMetallicRoughness"]["baseColorTexture"] = {"index": 0}
        materials.append(mat)
        prims.append({"attributes": attrs, "indices": len(accessors) - 1, "material": gi})
    gltf = {"asset": {"version": "2.0", "generator": "typeslides-probe"},
            "scene": 0, "scenes": [{"nodes": [0]}], "nodes": [{"mesh": 0, "name": "box"}],
            "meshes": [{"primitives": prims}], "materials": materials,
            "accessors": accessors, "bufferViews": views}
    if texture:
        img = add(checker())
        gltf["images"] = [{"bufferView": img, "mimeType": "image/png"}]
        gltf["samplers"] = [{"magFilter": 9728, "minFilter": 9728}]
        gltf["textures"] = [{"source": 0, "sampler": 0}]
    if spin:
        seconds, axis = spin
        times = [seconds * k / 4 for k in range(5)]
        import math
        quats = []
        for k in range(5):
            a = math.pi * 2 * (k + spin_from) / 4 / 2
            s = math.sin(a)
            q = [0.0, 0.0, 0.0, math.cos(a)]
            q["xyz".index(axis)] = s
            quats.append(q)
        tv = add(b"".join(struct.pack("<f", t) for t in times))
        accessors.append({"bufferView": tv, "componentType": 5126, "count": 5, "type": "SCALAR",
                          "min": [0.0], "max": [seconds]})
        ta = len(accessors) - 1
        qv = add(b"".join(struct.pack("<4f", *q) for q in quats))
        accessors.append({"bufferView": qv, "componentType": 5126, "count": 5, "type": "VEC4"})
        gltf["animations"] = [{"name": "spin", "samplers": [{"input": ta, "output": len(accessors) - 1,
                                                              "interpolation": "LINEAR"}],
                               "channels": [{"sampler": 0, "target": {"node": 0, "path": "rotation"}}]}]
    while len(bins) % 4:
        bins.append(0)
    gltf["buffers"] = [{"byteLength": len(bins)}]
    js = json.dumps(gltf, separators=(",", ":")).encode()
    while len(js) % 4:
        js += b" "
    body = struct.pack("<II", len(js), 0x4E4F534A) + js + struct.pack("<II", len(bins), 0x004E4942) + bytes(bins)
    return struct.pack("<III", 0x46546C67, 2, 12 + len(body)) + body


def sphere(radius=0.5, colour=(0.18, 0.18, 0.18, 1.0), metallic=0.0, roughness=1.0, rings=96, segments=192):
    """A smooth sphere `radius` metres across its half, one PBR material: every normal direction
    the camera sees, for reading the environment light."""
    import math
    pos, idx = [], []
    for i in range(rings + 1):
        th = math.pi * i / rings
        for j in range(segments + 1):
            ph = 2 * math.pi * j / segments
            pos.append((math.sin(th) * math.cos(ph), math.cos(th), math.sin(th) * math.sin(ph)))
    w = segments + 1
    for i in range(rings):
        for j in range(segments):
            a, b = i * w + j, (i + 1) * w + j
            idx += [a, a + 1, b, b, a + 1, b + 1]
    bins = bytearray()
    bins += b"".join(struct.pack("<3f", *(c * radius for c in p)) for p in pos)
    nor_off = len(bins)
    bins += b"".join(struct.pack("<3f", *p) for p in pos)
    idx_off = len(bins)
    bins += b"".join(struct.pack("<I", i) for i in idx)
    while len(bins) % 4:
        bins.append(0)
    n = len(pos)
    gltf = {"asset": {"version": "2.0", "generator": "typeslides-probe"},
            "scene": 0, "scenes": [{"nodes": [0]}], "nodes": [{"mesh": 0, "name": "sphere"}],
            "meshes": [{"primitives": [{"attributes": {"POSITION": 0, "NORMAL": 1}, "indices": 2, "material": 0}]}],
            "materials": [{"pbrMetallicRoughness": {"baseColorFactor": list(colour), "metallicFactor": metallic,
                                                     "roughnessFactor": roughness}}],
            "accessors": [
                {"bufferView": 0, "componentType": 5126, "count": n, "type": "VEC3",
                 "min": [-radius] * 3, "max": [radius] * 3},
                {"bufferView": 1, "componentType": 5126, "count": n, "type": "VEC3"},
                {"bufferView": 2, "componentType": 5125, "count": len(idx), "type": "SCALAR"}],
            "bufferViews": [
                {"buffer": 0, "byteOffset": 0, "byteLength": nor_off, "target": 34962},
                {"buffer": 0, "byteOffset": nor_off, "byteLength": idx_off - nor_off, "target": 34962},
                {"buffer": 0, "byteOffset": idx_off, "byteLength": len(idx) * 4, "target": 34963}],
            "buffers": [{"byteLength": len(bins)}]}
    js = json.dumps(gltf, separators=(",", ":")).encode()
    while len(js) % 4:
        js += b" "
    body = struct.pack("<II", len(js), 0x4E4F534A) + js + struct.pack("<II", len(bins), 0x004E4942) + bytes(bins)
    return struct.pack("<III", 0x46546C67, 2, 12 + len(body)) + body
