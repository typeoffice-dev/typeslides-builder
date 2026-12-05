"""Writes the probe decks: copies of VRT fixtures with one setting changed each, for reading
what PowerPoint draws where the VRT against PowerPoint left a rule open.

Usage: python3 -I make_decks.py <out dir>
Writes <out dir>/<probe>.pptx and colour-transforms.json (the grid of the colour probe).
"""

import json
import os
import re
import sys
import zipfile

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

from probe_deck import deck_at  # noqa: E402

# The last commit holding the fixtures the decks copy, deleted when the feature deck took their
# checks over.
FIXTURES_COMMIT = "f2cc0b84deaabf1144b6834ca70392c7f9a88b5e"
OUT = sys.argv[1]

def derive(src, name, edits):
    """edits: {part: fn(text)->text}"""
    zin = zipfile.ZipFile(deck_at(FIXTURES_COMMIT, 'testing/fixtures/' + src))
    zout = zipfile.ZipFile(os.path.join(OUT, name + '.pptx'), 'w', zipfile.ZIP_DEFLATED)
    for item in zin.infolist():
        data = zin.read(item.filename)
        if item.filename in edits:
            text = edits[item.filename](data.decode('utf-8'))
            data = text.encode('utf-8')
        zout.writestr(item, data)
    zout.close()

def sub1(pattern, repl):
    def f(s):
        n, k = re.subn(pattern, repl, s, count=1, flags=re.S)
        assert k == 1, pattern
        return n
    return f

def chain(*fs):
    def f(s):
        for g in fs:
            s = g(s)
        return s
    return f

# User shapes the chart names in c:userShapes, and the same drawing only related.
derive('chart-user-shapes.pptx', 'user-shapes-named', {})
derive('chart-user-shapes.pptx', 'user-shapes-unnamed', {
    'ppt/charts/chart1.xml': sub1(r'<c:userShapes r:id="rIdUserShapes"/>', ''),
})

# Legend order. 05_charts chart2 is a clustered bar chart with legend at b.
for bar in ('bar', 'col'):
    for grouping in ('clustered', 'stacked'):
        for pos in ('b', 'r', 't', 'l'):
            edits = [sub1(r'<c:barDir val="bar"/>', f'<c:barDir val="{bar}"/><c:grouping val="{grouping}"/>'),
                     sub1(r'<c:legendPos val="b"/>', f'<c:legendPos val="{pos}"/>')]
            if grouping == 'stacked':
                edits.append(sub1(r'<c:axId val="1"/><c:axId val="2"/></c:barChart>', '<c:overlap val="100"/><c:axId val="1"/><c:axId val="2"/></c:barChart>'))
            derive('writer/05_charts.pptx', f'legend-{bar}-{grouping}-{pos}', {'ppt/charts/chart2.xml': chain(*edits)})

# Autonumber bullet font: paragraph 1 Courier New, paragraph 2 no buFont, paragraph 3 +mn-lt.
def p5(s):
    parts = s.split('<a:buFont typeface="+mj-lt"/>')
    assert len(parts) == 4, len(parts)
    return parts[0] + '<a:buFont typeface="Courier New"/>' + parts[1] + '' + parts[2] + '<a:buFont typeface="+mn-lt"/>' + parts[3]
derive('auto-numbering.pptx', 'bullet-font-number', {'ppt/slides/slide2.xml': p5})
# A character bullet with buFont +mj-lt and one with Courier New.
def p5b(s):
    s = s.replace('<a:buAutoNum type="arabicPeriod" startAt="9"/>', '<a:buChar char="&#8226;"/>', 1)
    s = s.replace('<a:buFont typeface="+mj-lt"/><a:buAutoNum type="arabicPeriod" startAt="9"/>', '<a:buFont typeface="Courier New"/><a:buChar char="o"/>', 1)
    return s
derive('auto-numbering.pptx', 'bullet-font-character', {'ppt/slides/slide2.xml': p5b})

# alphaOutset on a gradient fill.
def p4(s):
    grad = '<a:gradFill><a:gsLst><a:gs pos="0"><a:srgbClr val="FF0000"/></a:gs><a:gs pos="100000"><a:srgbClr val="00FF00"/></a:gs></a:gsLst><a:lin ang="0" scaled="0"/></a:gradFill>'
    s = sub1(r'(<p:cNvPr id="6" name="outset rectangle"/>.*?)<a:solidFill><a:srgbClr val="0000FF"/></a:solidFill>', r'\g<1>' + grad)(s)
    return s
derive('source-pixel-effects.pptx', 'alpha-outset', {'ppt/slides/slide1.xml': p4})

# The writer-26 cube under variants.
cube = 'writer/26_shadows_3d.pptx'
derive(cube, 'three-d-rect', {'ppt/slides/slide2.xml': sub1(r'prst="cube"', 'prst="rect"')})
derive(cube, 'three-d-no-backdrop', {'ppt/slides/slide2.xml': sub1(r'<a:backdrop>.*?</a:backdrop>', '')})
derive(cube, 'three-d-ortho-rot', {'ppt/slides/slide2.xml': sub1(r'prst="isometricTopUp"', 'prst="orthographicFront"')})
derive(cube, 'three-d-no-rot', {'ppt/slides/slide2.xml': sub1(r'<a:camera prst="isometricTopUp"><a:rot[^>]*/></a:camera>', '<a:camera prst="isometricTopUp"/>')})
derive(cube, 'three-d-no-bevel', {'ppt/slides/slide2.xml': sub1(r'<a:bevelT[^>]*/>', '')})

# A p:sp without geometry, filled, with text, beside a picture without geometry.
def p3(s):
    sp = ('<p:sp><p:nvSpPr><p:cNvPr id="40" name="sp no geometry"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr>'
          '<a:xfrm><a:off x="5000000" y="4191000"/><a:ext cx="1905000" cy="1143000"/></a:xfrm>'
          '<a:solidFill><a:srgbClr val="FF00FF"/></a:solidFill><a:ln w="38100"><a:solidFill><a:srgbClr val="000000"/></a:solidFill></a:ln></p:spPr>'
          '<p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US" sz="2000"/><a:t>no geometry</a:t></a:r></a:p></p:txBody></p:sp>')
    return sub1(r'</p:spTree>', sp + '</p:spTree>')(s)
derive('picture-geometry.pptx', 'no-geometry', {'ppt/slides/slide1.xml': p3})

# Colour transforms, one rectangle per base colour and transform.
BASES = ['336699', 'C0504D', '9BBB59', '4F81BD', 'F79646', '808080', '1F1F1F', 'E6E6E6', '00FF80', 'FF0000']
TRANSFORMS = ['<a:redMod val="50000"/>', '<a:redMod val="200000"/>', '<a:greenMod val="150000"/>',
              '<a:blueMod val="70000"/>', '<a:redOff val="20000"/>', '<a:redOff val="-20000"/>',
              '<a:red val="50000"/>', '<a:green val="0"/>', '<a:inv/>', '<a:gray/>', '<a:comp/>',
              '<a:redMod val="150000"/><a:lumMod val="70000"/>', '<a:lumMod val="70000"/><a:redMod val="150000"/>',
              '<a:inv/><a:lumMod val="70000"/>', '<a:gamma/>', '<a:invGamma/>', '<a:blue val="100000"/><a:blueOff val="-30000"/>']
def p7(s):
    shapes = []
    n = 100
    size = 440000
    for row, base in enumerate(BASES):
        for col, t in enumerate(TRANSFORMS):
            n += 1
            shapes.append(f'<p:sp><p:nvSpPr><p:cNvPr id="{n}" name="{base} {col}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr>'
                          f'<a:xfrm><a:off x="{100000 + col * 500000}" y="{100000 + row * 500000}"/><a:ext cx="{size}" cy="{size}"/></a:xfrm>'
                          f'<a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:solidFill><a:srgbClr val="{base}">{t}</a:srgbClr></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr></p:sp>')
    return re.sub(r'(<p:grpSpPr/>|<p:grpSpPr>.*?</p:grpSpPr>).*</p:spTree>', lambda m: m.group(1) + ''.join(shapes) + '</p:spTree>', s, count=1, flags=re.S)
derive('writer/01_hello_world.pptx', 'colour-transforms', {'ppt/slides/slide1.xml': p7})
json.dump({'bases': BASES, 'transforms': TRANSFORMS, 'size': 440000, 'step': 500000, 'origin': 100000},
          open(os.path.join(OUT, 'colour-transforms.json'), 'w'))

# Data label flags a c:dLbls leaves out.
LBL = {
    'only-val': '<c:dLbls><c:showVal val="1"/></c:dLbls>',
    'empty': '<c:dLbls/>',
    'only-cat': '<c:dLbls><c:showCatName val="1"/></c:dLbls>',
    'val-no-key': '<c:dLbls><c:showLegendKey val="0"/><c:showVal val="1"/></c:dLbls>',
    'all-stated-val': '<c:dLbls><c:showLegendKey val="0"/><c:showVal val="1"/><c:showCatName val="0"/><c:showSerName val="0"/><c:showPercent val="0"/><c:showBubbleSize val="0"/></c:dLbls>',
    'series-only-val': None,
}
for name, lbl in LBL.items():
    if lbl is None:
        # The chart level states every flag off; one series states only showVal.
        f = chain(sub1(r'<c:dLbls><c:showVal val="1"/></c:dLbls>', LBL['all-stated-val'].replace('<c:showVal val="1"/>', '<c:showVal val="0"/>')),
                  sub1(r'(<c:ser><c:idx val="0"/>.*?)(<c:cat>)', r'\g<1><c:dLbls><c:showVal val="1"/></c:dLbls>\g<2>'))
    else:
        f = sub1(r'<c:dLbls><c:showVal val="1"/></c:dLbls>', lbl)
    derive('writer/05_charts.pptx', f'label-parts-{name}', {'ppt/charts/chart1.xml': f})
derive('writer/05_charts.pptx', 'label-parts-pie-only-val', {'ppt/charts/chart3.xml': sub1(r'<c:dLbls><c:delete val="1"/></c:dLbls>', '<c:dLbls><c:showVal val="1"/></c:dLbls>')})

# Which presets PowerPoint extrudes, under the writer-26 scene.
def p9(s):
    m = re.search(r'<p:sp><p:nvSpPr><p:cNvPr id="3".*?</p:sp>', s, re.S)
    shape = m.group(0)
    shapes = []
    presets = ['rect', 'cube', 'can', 'bevel', 'foldedCorner', 'smileyFace', 'donut', 'flowChartMagneticDisk', 'star5', 'roundRect', 'frame', 'plaque']
    for k, prst in enumerate(presets):
        x = 300000 + (k % 4) * 2200000
        y = 900000 + (k // 4) * 1400000
        t = shape.replace('prst="cube"', f'prst="{prst}"').replace('id="3"', f'id="{30 + k}"')
        t = re.sub(r'<a:off x="\d+" y="\d+"/><a:ext cx="\d+" cy="\d+"/>', f'<a:off x="{x}" y="{y}"/><a:ext cx="1400000" cy="900000"/>', t, count=1)
        t = t.replace('extrusionH="228600"', 'extrusionH="152400"')
        shapes.append(t)
    return s.replace(shape, ''.join(shapes))
derive(cube, 'three-d-presets', {'ppt/slides/slide2.xml': p9})

# Superscript and subscript size and offset at several baseline values.
def p10(s):
    paras = []
    for b in [10000, 30000, 50000, 100000, -10000, -25000, -50000]:
        paras.append(f'<a:p><a:r><a:rPr lang="en-US" sz="2400"/><a:t>Hx</a:t></a:r><a:r><a:rPr lang="en-US" sz="2400" baseline="{b}"/><a:t>2b{b}</a:t></a:r><a:r><a:rPr lang="en-US" sz="2400"/><a:t>y</a:t></a:r></a:p>')
    body = '<p:txBody><a:bodyPr/><a:lstStyle/>' + ''.join(paras) + '</p:txBody>'
    return re.sub(r'(<p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:pPr algn="ctr"/>.*?</p:txBody>)', body, s, count=1, flags=re.S)
derive('writer/03_rich_text.pptx', 'scripts-raised', {'ppt/slides/slide1.xml': p10})

def p10b(s):
    paras = []
    for b in [-10000, -25000, -40000, -50000, 100000]:
        paras.append(f'<a:p><a:r><a:rPr lang="en-US" sz="2400"/><a:t>Hx</a:t></a:r><a:r><a:rPr lang="en-US" sz="2400" baseline="{b}"/><a:t>2b{b}</a:t></a:r><a:r><a:rPr lang="en-US" sz="2400"/><a:t>y</a:t></a:r></a:p>')
    body = '<p:txBody><a:bodyPr/><a:lstStyle/>' + ''.join(paras) + '</p:txBody>'
    s = re.sub(r'(<p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:pPr algn="ctr"/>.*?</p:txBody>)', body, s, count=1, flags=re.S)
    # Move the box up so every line stays on the page.
    return s.replace('<a:off x="457200" y="4114800"/>', '<a:off x="4572000" y="914400"/>', 1)
derive('writer/03_rich_text.pptx', 'scripts-lowered', {'ppt/slides/slide1.xml': p10b})

# Table cells stacking their letters: rotated-cells.pptx with the spanning cell and the
# breaking cell as wordArtVert and the unwrapped cell as wordArtVertRtl.
def wordart_cells(s):
    s = sub1(r'<a:tcPr vert="vert">', '<a:tcPr vert="wordArtVert">')(s)
    s = sub1(r'<a:tcPr vert="vert270"><a:solidFill><a:srgbClr val="FBE5D6"/>', '<a:tcPr vert="wordArtVert"><a:solidFill><a:srgbClr val="FBE5D6"/>')(s)
    return sub1(r'<a:tcPr vert="vert270"><a:solidFill><a:srgbClr val="E2F0D9"/>', '<a:tcPr vert="wordArtVertRtl"><a:solidFill><a:srgbClr val="E2F0D9"/>')(s)
derive('rotated-cells.pptx', 'wordart-vert-cells', {'ppt/slides/slide1.xml': wordart_cells})
