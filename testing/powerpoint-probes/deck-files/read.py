"""Reads what the deck-files probe's packages hold into readings.json.

Usage: python3 read.py <readings.json> <opens.tsv> <name>=<deck.pptx>...

For each package it records the application that wrote it (docProps/app.xml), every part whose
content type is the smart tags, the theme variant manager or a theme manager type with its length
and SHA-256 (and the root element of an XML part), every relationship of the smart tags or theme
variants type or targeting such a part with the part that holds it (`""` for the package root), the
presentation's p:smartTags and every thm15:themeVariant with the part holding it, its extension URI,
and whether its r:id resolves, in that part's own relationships, to a smart tags or theme manager
part. Ids are matched within the part that holds them, never across parts. It also records every
run property carrying a smart tag id (`a:rPr@smtId`) and every thm15:themeFamily (a theme's name,
id and variant id) with its part and values.
<opens.tsv> holds what the open probe printed for each package, one `<name>\t<line>` per line.
"""
import hashlib
import json
import posixpath
import re
import sys
import zipfile

from lxml import etree

CT = "http://schemas.openxmlformats.org/package/2006/content-types"
PR = "http://schemas.openxmlformats.org/package/2006/relationships"
R = "http://schemas.openxmlformats.org/officeDocument/2006/relationships"
P = "http://schemas.openxmlformats.org/presentationml/2006/main"
A = "http://schemas.openxmlformats.org/drawingml/2006/main"
THM15 = "http://schemas.microsoft.com/office/thememl/2012/main"
SMART_TAGS_REL = "http://schemas.microsoft.com/office/2006/relationships/smartTags"
SMART_TAGS_CT = "application/vnd.ms-powerpoint.smartTags"
THEME_MANAGER_CT = "application/vnd.openxmlformats-officedocument.themeManager+xml"
THEME_VARIANTS_REL = "http://schemas.microsoft.com/office/2011/relationships/themeVariants"
THEME_VARIANT_MANAGER_CT = "application/vnd.ms-office.themeVariantManager+xml"


def content_types(z):
    root = etree.fromstring(z.read("[Content_Types].xml"))
    defaults = {d.get("Extension").lower(): d.get("ContentType") for d in root.iter(f"{{{CT}}}Default")}
    overrides = {o.get("PartName").lstrip("/"): o.get("ContentType") for o in root.iter(f"{{{CT}}}Override")}
    return {n: overrides.get(n) or defaults.get(n.rsplit(".", 1)[-1].lower()) for n in z.namelist()}


def rels_of(z, part):
    folder, name = posixpath.split(part)
    path = posixpath.join(folder, "_rels", name + ".rels")
    if path not in z.namelist():
        return {}
    out = {}
    for r in etree.fromstring(z.read(path)).iter(f"{{{PR}}}Relationship"):
        target = r.get("Target")
        if r.get("TargetMode") != "External":
            target = posixpath.normpath(posixpath.join(folder, target)).lstrip("/")
        out[r.get("Id")] = {"type": r.get("Type"), "target": target}
    return out


def read(path):
    z = zipfile.ZipFile(path)
    names = z.namelist()
    types = content_types(z)
    app = z.read("docProps/app.xml").decode("utf-8") if "docProps/app.xml" in names else ""
    wanted = {SMART_TAGS_CT, THEME_MANAGER_CT, THEME_VARIANT_MANAGER_CT}
    parts = []
    for n in names:
        if types.get(n) in wanted:
            data = z.read(n)
            entry = {"part": n, "content_type": types[n], "length": len(data),
                     "sha256": hashlib.sha256(data).hexdigest()}
            if types[n] != SMART_TAGS_CT:
                entry["root"] = etree.QName(etree.fromstring(data)).text
            parts.append(entry)
    special = {p["part"] for p in parts}
    relationships = []
    for n in [""] + names:
        if n and (n.endswith(".rels") or not n.endswith(".xml")):
            continue
        for rid, r in rels_of(z, n).items():
            if r["type"] in (SMART_TAGS_REL, THEME_VARIANTS_REL) or r["target"] in special:
                relationships.append({"part": n, "id": rid, **r})
    references = []
    tagged_runs = []
    theme_families = []
    for n in names:
        if not n.endswith(".xml") or n.endswith(".rels") or n == "[Content_Types].xml":
            continue
        data = z.read(n)
        if b"smtId" in data:
            for e in etree.fromstring(data).iter(f"{{{A}}}rPr", f"{{{A}}}endParaRPr"):
                if e.get("smtId") is not None:
                    tagged_runs.append({"part": n, "smtId": e.get("smtId")})
        if b"themeFamily" in data:
            for e in etree.fromstring(data).iter(f"{{{THM15}}}themeFamily"):
                theme_families.append({"part": n, "name": e.get("name"), "id": e.get("id"), "vid": e.get("vid")})
        if b"smartTags" not in data and b"themeVariant" not in data:
            continue
        root = etree.fromstring(data)
        rels = rels_of(z, n)
        found = [(e, "p:smartTags") for e in root.iter(f"{{{P}}}smartTags")]
        found += [(e, "thm15:themeVariant") for e in root.iter(f"{{{THM15}}}themeVariant")]
        for e, label in found:
            rid = e.get(f"{{{R}}}id")
            ext = next((a for a in e.iterancestors() if etree.QName(a).localname == "ext"), None)
            target = rels.get(rid, {}).get("target")
            references.append({
                "part": n, "element": label, "r:id": rid,
                "extension_uri": ext.get("uri") if ext is not None else None,
                "resolves_to": target if target in special else None,
            })
    return {
        "application": (re.search(r"<Application>([^<]*)", app) or [None, None])[1],
        "app_version": (re.search(r"<AppVersion>([^<]*)", app) or [None, None])[1],
        "parts": parts, "relationships": relationships, "references": references,
        "tagged_runs": tagged_runs, "theme_families": theme_families,
    }


def main():
    out, opens_path = sys.argv[1], sys.argv[2]
    opens = {}
    with open(opens_path) as f:
        for line in f:
            name, _, said = line.rstrip("\n").partition("\t")
            opens[name] = said
    readings = {}
    for arg in sys.argv[3:]:
        name, path = arg.split("=", 1)
        try:
            readings[name] = {"open": opens.get(name), **read(path)}
        except (OSError, zipfile.BadZipFile, KeyError) as e:
            readings[name] = {"open": opens.get(name), "missing": str(e)}
    with open(out, "w") as f:
        json.dump(readings, f, indent=2)
        f.write("\n")


if __name__ == "__main__":
    main()
