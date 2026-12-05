"""Writes presets.pptx: the presets named in <names file> in a grid of 8 by 6 red shapes with no line,
one slide for each adjust value in <values>, every adjust value of a preset set to it.

Usage: python3 -I make_presets.py <base.pptx> <out.pptx> <names file> <adjusts.json> <values>
<adjusts.json> is {"adjs": {<preset>: [<adjust name>...]}}; <values> is `0,20000,60000,100000`.
Writes <out.pptx>.names.json (the names on each slide) beside the deck.
"""
import re, sys, zipfile, json
base, dst, names_file = sys.argv[1:4]
names = [l.strip() for l in open(names_file) if l.strip()]
adjs = json.load(open(sys.argv[4]))['adjs']
values = [int(v) for v in sys.argv[5].split(',')]
z = zipfile.ZipFile(base)
slide_tpl = z.read('ppt/slides/slide1.xml').decode('utf8')
rels_tpl = z.read('ppt/slides/_rels/slide1.xml.rels').decode('utf8')
ct = z.read('[Content_Types].xml').decode('utf8')
pres = z.read('ppt/presentation.xml').decode('utf8')
prels = z.read('ppt/_rels/presentation.xml.rels').decode('utf8')
W, H = 12192120, 6858000
COLS, ROWS = 8, 6
cw, ch = W // COLS, H // ROWS
pad = 150000
per = COLS * ROWS
out = zipfile.ZipFile(dst, 'w', zipfile.ZIP_DEFLATED)
skip = {'ppt/slides/slide1.xml', 'ppt/slides/_rels/slide1.xml.rels', '[Content_Types].xml', 'ppt/presentation.xml', 'ppt/_rels/presentation.xml.rels'}
for i in z.infolist():
    if i.filename not in skip: out.writestr(i, z.read(i.filename))
overrides, new_rels, ids = [], [], []
slides = [names for _ in values]
for n, chunk in enumerate(slides, 1):
    body = '<p:sp><p:nvSpPr><p:cNvPr id="2" name="back"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="%d" cy="%d"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:solidFill><a:srgbClr val="FFFFFF"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr></p:sp>' % (W, H)
    val = values[n - 1]
    for k, name in enumerate(chunk):
        av = ''.join('<a:gd name="%s" fmla="val %d"/>' % (a, val) for a in adjs.get(name, []))
        x = (k % COLS) * cw + pad; y = (k // COLS) * ch + pad
        body += ('<p:sp><p:nvSpPr><p:cNvPr id="%d" name="%s"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="%d" y="%d"/><a:ext cx="%d" cy="%d"/></a:xfrm>'
                 '<a:prstGeom prst="%s"><a:avLst>%s</a:avLst></a:prstGeom><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr></p:sp>') % (10 + k, name, x, y, cw - 2 * pad, ch - 2 * pad, name, av)
    s = re.sub(r'(<p:grpSpPr>.*?</p:grpSpPr>).*?(</p:spTree>)', lambda m: m.group(1) + body + m.group(2), slide_tpl, count=1, flags=re.S)
    s = re.sub(r'<p:timing.*?</p:timing>', '', s, flags=re.S)
    out.writestr(f'ppt/slides/slide{n}.xml', s); out.writestr(f'ppt/slides/_rels/slide{n}.xml.rels', rels_tpl)
    overrides.append(f'<Override PartName="/ppt/slides/slide{n}.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.slide+xml"/>')
    new_rels.append(f'<Relationship Id="rIdP{n}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide" Target="slides/slide{n}.xml"/>')
    ids.append(f'<p:sldId id="{300+n}" r:id="rIdP{n}"/>')
ct = re.sub(r'<Override PartName="/ppt/slides/slide1.xml"[^>]*/>', '', ct).replace('</Types>', ''.join(overrides) + '</Types>')
prels = re.sub(r'<Relationship [^>]*Target="slides/slide1.xml"[^>]*/>', '', prels).replace('</Relationships>', ''.join(new_rels) + '</Relationships>')
pres = re.sub(r'<p:sldIdLst>.*?</p:sldIdLst>', '<p:sldIdLst>' + ''.join(ids) + '</p:sldIdLst>', pres, flags=re.S)
out.writestr('[Content_Types].xml', ct); out.writestr('ppt/presentation.xml', pres); out.writestr('ppt/_rels/presentation.xml.rels', prels)
out.close()
json.dump(slides, open(dst + '.names.json', 'w'))
print(len(slides), 'slides')
