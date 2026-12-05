"""Writes XML instances of the ECMA-376 schemas and of the extension namespaces the Open XML
SDK describes, for every part root the model types.

Usage: python3 generate.py <ecma-376-dir> <open-xml-sdk-dir> <out-dir>

The schema files are checked against the SHA-256 values in TypeCORE's testing/schemas/README.md
first; a mismatch stops the run. The ECMA-376 schema files walked are the ones
`scripts/model-gen.json` names.

Each instance is generated from the schemas alone, never from the model, so a row the
model reads wrongly or not at all shows up when the instance is read and written
back. The extension namespaces have no XSD; `sdk_xsd.py` writes one per namespace from the
SDK descriptions and `hosts.py` says where an instance carries each extension element.
Generation repeats per root until every choice option, every enumeration token and every
element and attribute reachable from that root has appeared in some instance; each
instance is checked against the schemas before it is written. A preset geometry's adjust
list then states every adjust value the preset takes, in the standard's order
(TypeCORE's `testing/schemas/ecma-376-geometries/presetShapeDefinitions.xml` and
`scripts/geometry-errata.xml`), or none: PowerPoint asks
to repair any other list, and model validation refuses it. Output files are named
`<prefix>_<local>.<n>.xml`.
"""
import copy
import glob
import json
import os
import sys
import xml.etree.ElementTree as ET

from lxml import etree

from hosts import NO_INSTANCE, Hosts, mc_prefixes
from schemas import HOST_SCHEMA, MC, W, XML_NAMESPACE_SCHEMA, Schemas, load_json
from sdk_xsd import Synthesis
from reach import reachable, used_uris
from walker import Generator

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
import typecore_checkout  # noqa: E402

sys.path.insert(0, typecore_checkout.schemas())
import verify  # noqa: E402

SCOPE = typecore_checkout.xsd_scope()
# Part roots of the ECMA-376 namespaces (typeslides_pptx::ROOT_ELEMENTS without the
# extension namespaces, whose roots come from the SDK part descriptions).
ROOTS = ["a:tblStyleLst", "a:theme", "a:themeOverride", "c:chartSpace", "c:userShapes",
         "dgm:colorsDef", "dgm:dataModel", "dgm:layoutDef", "dgm:styleDef", "p:cmAuthorLst",
         "p:cmLst", "p:handoutMaster", "p:notes", "p:notesMaster", "p:presentation",
         "p:presentationPr", "p:sld", "p:sldLayout", "p:sldMaster", "p:sldSyncPr", "p:tagLst",
         "p:viewPr"]
# Fragment roots: elements no part root reaches that the model types, whose instances
# `instances` reads on their own: Office Math inside `a14:m` and the math settings
# (`m:mathPr`).
FRAGMENT_ROOTS = ["m:oMathPara", "m:mathPr"]
# In-scope complex types no instance reaches, and why: the types whose rows no
# presentation instance can hold (`testing/coverage/no-instance.json`), and these.
# Simple elements PowerPoint holds the value of in a `val` attribute, the only form it opens
# (testing/powerpoint-probes/chartex-simple-forms); the model writes them back so.
VALUE_ATTRIBUTES = ["cx:binSize", "cx:binCount", "cx:axisId"]
UNREACHED = {
    "CT_Extension": "the extension hosts write ext themselves, around the element they place",
}
with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "coverage", "no-instance.json"),
          encoding="utf-8") as _f:
    UNREACHED.update({e["owner"].split(":")[1]: e["reason"] for e in json.load(_f)
                      if e.get("owner", "").split(":")[-1].startswith("CT_")})
# Complex types of the extension namespaces no instance reaches, and why.
EXTENSION_UNREACHED = {
    "p14:CT_ContentPartNonVisual": "its only host is p:contentPart, which the XSD types as p:CT_Rel; the SDK's "
                                   "p:CT_ContentPart is in no XSD",
}
MAX_INSTANCES = 2000
ROWS = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "coverage", "rows.json")


def extension_roots(sdk_dir, synthesis):
    """`ct/prefix:root` of every part the SDK describes whose root is in an extension namespace."""
    out = []
    for path in sorted(glob.glob(os.path.join(sdk_dir, "parts", "*.json"))):
        part = load_json(path)
        root = part.get("Root")
        if root and root.split(":")[0] in synthesis.extension:
            out.append(f"{root}/{root.split(':')[0]}:{part['RootElement']}")
    return out


def compile_schema(s, out_dir, synthetic):
    xml_xsd = os.path.join(out_dir, "xml.xsd.tmp")
    with open(xml_xsd, "w") as f:
        f.write(XML_NAMESPACE_SCHEMA)
    host_xsd = os.path.join(out_dir, "host.xsd.tmp")
    with open(host_xsd, "w") as f:
        f.write(HOST_SCHEMA)
    wrapper = ['<xsd:schema xmlns:xsd="http://www.w3.org/2001/XMLSchema">',
               f'<xsd:import namespace="http://www.w3.org/XML/1998/namespace" schemaLocation="{os.path.abspath(xml_xsd)}"/>',
               f'<xsd:import namespace="{W}" schemaLocation="{os.path.abspath(host_xsd)}"/>']
    seen = set()
    for tns, path in s.files:
        if tns and tns not in seen and os.path.basename(path) != "mc.xsd":
            seen.add(tns)
            wrapper.append(f'<xsd:import namespace="{tns}" schemaLocation="{os.path.abspath(path)}"/>')
    wrapper.append("</xsd:schema>")
    try:
        schema = etree.XMLSchema(etree.fromstring("\n".join(wrapper).encode()))
    except etree.XMLSchemaParseError as e:
        sys.exit(f"the schemas do not compile: {e}")
    for path in [xml_xsd, host_xsd] + [p for _, p in synthetic]:
        os.remove(path)
    return schema


def invalid(schema, node):
    """Why `node` is not valid, after markup compatibility: each `mc:AlternateContent` is
    replaced by its `mc:Fallback`, and each `mc:Choice` element is checked on its own."""
    resolved = copy.deepcopy(node)
    fragments = []
    while True:
        ac = next(resolved.iter("{%s}AlternateContent" % MC), None)
        if ac is None:
            break
        choice = ac.find("{%s}Choice" % MC)
        fragments += list(choice) if choice is not None else []
        fallback = ac.find("{%s}Fallback" % MC)
        parent = ac.getparent()
        at = parent.index(ac)
        parent.remove(ac)
        for i, c in enumerate(list(fallback) if fallback is not None else []):
            parent.insert(at + i, c)
    if not schema.validate(resolved):
        err = schema.error_log.last_error
        return f"{err.message} (line {err.line})"
    for f in fragments:
        why = invalid(schema, f)
        if why:
            return f"in {f.tag}: {why}"
    return None


HERE = os.path.dirname(os.path.abspath(__file__))
A = "http://schemas.openxmlformats.org/drawingml/2006/main"
PRESETS = typecore_checkout.schemas("ecma-376-geometries", "presetShapeDefinitions.xml")
ERRATA = typecore_checkout.path("scripts", "geometry-errata.xml")


def preset_adjusts():
    """Each preset geometry's adjust value names, in the order the standard lists them:
    the published definitions, with the presets the errata supply."""
    def names(definition):
        av = definition.find("{%s}avLst" % A)
        return [] if av is None else [gd.get("name") for gd in av.findall("{%s}gd" % A)]
    out = {d.tag: names(d) for d in ET.parse(PRESETS).getroot()}
    for shape in ET.parse(ERRATA).getroot().findall("shape"):
        out[shape.get("name")] = names(shape[0])
    return out


def conform_adjusts(node, adjusts):
    """Makes every preset geometry's non-empty adjust list state each adjust value its preset
    takes, in order, each with the formula the list's first guide holds, or nothing when
    the preset takes none."""
    for geom in node.iter("{%s}prstGeom" % A):
        names = adjusts.get(geom.get("prst"))
        av = geom.find("{%s}avLst" % A)
        if names is None or av is None or len(av) == 0:
            continue
        fmla = av[0].get("fmla")
        for gd in list(av):
            av.remove(gd)
        for name in names:
            etree.SubElement(av, "{%s}gd" % A, name=name, fmla=fmla)


def value_attributes(s, node):
    """Moves the text of every element of `VALUE_ATTRIBUTES` into its `val` attribute."""
    for el in node.iter(*[s.clark(q) for q in VALUE_ATTRIBUTES]):
        if el.text is not None and not el.attrib:
            el.set("val", el.text)
            el.text = None


def write_instance(s, g, node, out_dir, stem, adjusts):
    nsmap = {s.prefix_of[u]: u for u in sorted(used_uris(node) | mc_prefixes(node, s.uri_of)) if u in s.prefix_of}
    etree.cleanup_namespaces(node, top_nsmap=nsmap)
    with open(os.path.join(out_dir, f"{stem}.xml"), "wb") as f:
        f.write(etree.tostring(node, xml_declaration=True, encoding="UTF-8", standalone=True))
    # The same instance with every value in the form the model writes it back.
    for element, attr, c in g.expect:
        if attr is None:
            element.text = c
        else:
            element.set(attr, c)
    conform_adjusts(node, adjusts)
    value_attributes(s, node)
    with open(os.path.join(out_dir, f"{stem}.expected"), "wb") as f:
        f.write(etree.tostring(node, xml_declaration=True, encoding="UTF-8", standalone=True))


def coverage_rows(s, covered):
    """The rows of `testing/coverage/rows.json` the covered entries show."""
    out = set()
    for row in covered:
        if row[0] in ("attr", "child"):
            url, _, _, name = row[1]
            owner = f"{s.url_prefix.get(url, '?')}:{name}"
            out.add((owner, s.qname(row[2]) if row[2].startswith("{") else row[2],
                     "Attribute" if row[0] == "attr" else "Child"))
        elif row[0] == "host":
            # An element an `ext` holds is a child row of the type the SDK gives that `ext`,
            # and that `ext` a child row of the SDK's list type.
            if row[3] is not None:
                out.add((row[3], row[2].split("/")[1], "Child"))
            if len(row) > 4 and row[4] is not None:
                out.add((row[4][0], row[4][1], "Child"))
        elif row[0] == "token":
            uri, local = row[1]
            out.add((f"{s.prefix_of.get(uri, '?')}:{local}", row[2], "Token"))
    return out


def report(s, synthesis, covered):
    """Per namespace, the coverage rows some instance shows. A namespace with rows and no
    covered row fails the run unless `NO_INSTANCE` says why."""
    with open(ROWS, encoding="utf-8") as f:
        rows = {tuple(r) for r in json.load(f)}
    shown = coverage_rows(s, covered) & rows
    failed = []
    print("rows shown by an instance, per namespace (rows.json):")
    for prefix in sorted({r[0].split(":")[0] for r in rows}):
        total = {r for r in rows if r[0].split(":")[0] == prefix}
        n = len(total & shown)
        note = f"  ({NO_INSTANCE[prefix]})" if prefix in NO_INSTANCE else ""
        print(f"  {prefix:8} {n:5} of {len(total):5}{note}")
        if n == 0 and prefix in synthesis.extension and prefix not in NO_INSTANCE:
            failed.append(prefix)
    ext_rows = {r for r in rows if r[0].split(":")[0] in synthesis.extension}
    print(f"  extension namespaces: {len(ext_rows & shown)} of {len(ext_rows)} row(s); "
          f"all namespaces: {len(shown)} of {len(rows)} row(s)")
    for row in sorted(ext_rows - shown):
        if row[0].split(":")[0] not in NO_INSTANCE:
            print(f"  not shown: {row[0]} {row[1]} ({row[2]})")
    for prefix in failed:
        print(f"  no instance shows a row of {prefix}")
    return failed


def prepare(ecma, sdk_dir, out_dir):
    """The schemas with those of the extension namespaces written into `out_dir` (emptied of
    instances) and added: (schemas, synthesis, hosts, extension roots, problems, synthetic
    schema files)."""
    verify.require(ecma)
    verify.require(sdk_dir)
    s = Schemas(ecma, sdk_dir)
    os.makedirs(out_dir, exist_ok=True)
    for f in glob.glob(os.path.join(out_dir, "*.xml")) + glob.glob(os.path.join(out_dir, "*.expected")):
        os.remove(f)
    synthesis = Synthesis(sdk_dir, s)
    hosts = Hosts(synthesis)
    roots = extension_roots(sdk_dir, synthesis)
    synthesis.emit_all()
    placed = hosts.items() + roots
    types_of = {}
    for i in placed:
        types_of.setdefault(i.split("/")[1], set()).add(i.split("/")[0])
    problems = [p for p in (synthesis.declare(i, len(types_of[i.split("/")[1]]) > 1) for i in placed) if p]
    synthetic = synthesis.write(out_dir, s.files)
    for _, path in synthetic:
        s.add(path, synthetic=True)
    return s, synthesis, hosts, roots, problems, synthetic


def main(ecma, sdk_dir, out_dir):
    s, synthesis, hosts, roots, problems, synthetic = prepare(ecma, sdk_dir, out_dir)
    for p in sorted(set(problems + synthesis.unresolved)):
        print(f"  not described: {p}")
    schema = compile_schema(s, out_dir, synthetic)
    adjusts = preset_adjusts()
    total = 0
    uncovered = 0
    reached_types = set()
    covered = set()
    for root in ROOTS + FRAGMENT_ROOTS + [r.split("/")[1] for r in roots]:
        prefix, local = root.split(":")
        decl = s.tables["element"][(s.uri_of[prefix], local)]
        g = Generator(s, hosts)
        target = reachable(g, decl)
        count = 0
        while count < MAX_INSTANCES and not target <= g.covered:
            g.expanded = set()
            g.expect = []
            g.held = []
            node = g.element(decl, 0, [])
            conform_adjusts(node, adjusts)
            why = invalid(schema, node)
            for child, holder in g.held:
                wrapper = s.make(s.clark(holder))
                wrapper.append(copy.deepcopy(child))
                why = why or invalid(schema, wrapper)
            if why:
                sys.exit(f"{root} instance {count} is not valid: {why}")
            count += 1
            write_instance(s, g, node, out_dir, f"{prefix}_{local}.{count}", adjusts)
        total += count
        covered |= g.covered
        reached_types |= {r[1] for r in target if r[0] == "type"}
        missed = sorted(target - g.covered, key=repr)
        print(f"{root}: {count} instance(s), {len(target) - len(missed)} of {len(target)} row(s) covered")
        for row in missed[:20]:
            print(f"  not covered: {row}")
        uncovered += len(missed)
    unreached = []
    for (tns, name), node in sorted(s.tables["complexType"].items(), key=lambda kv: (kv[0][0] or "", kv[0][1])):
        if Generator.key(node) in reached_types:
            continue
        if s.is_synthetic(node):
            qname = s.ct_name(node)
            if qname in synthesis.holders.values():
                continue
            if qname in hosts.ext_types:
                print(f"  not reached, as listed: {qname} (the type of an ext the extension hosts write)")
            elif qname in EXTENSION_UNREACHED or qname.split(":")[0] in NO_INSTANCE:
                print(f"  not reached, as listed: {qname} "
                      f"({EXTENSION_UNREACHED.get(qname) or NO_INSTANCE[qname.split(':')[0]]})")
            else:
                unreached.append(qname)
        elif os.path.basename(node.getroottree().docinfo.URL) in SCOPE:
            if name in UNREACHED:
                print(f"  not reached, as listed: {name} ({UNREACHED[name]})")
            else:
                unreached.append(f"{os.path.basename(node.getroottree().docinfo.URL)} {name}")
    for u in unreached:
        print(f"  not reached: {u}")
    failed = report(s, synthesis, covered)
    print(f"{total} instance(s), {uncovered} row(s) not covered, {len(unreached)} type(s) not reached")
    if uncovered or unreached or failed:
        sys.exit(1)


if __name__ == "__main__":
    if len(sys.argv) != 4:
        sys.exit(__doc__)
    main(*sys.argv[1:])
