"""Adds three tag lists to the first slide of a deck; see README.md."""
import sys, zipfile, re
src, out = sys.argv[1], sys.argv[2]
zin = zipfile.ZipFile(src)
zout = zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED)
P = 'xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"'
tags = {
 "ppt/tags/tag1.xml": [("beta","2"),("alpha","1"),("Gamma","3")],
 "ppt/tags/tag2.xml": [("alpha","1"),("beta","2"),("delta","4")],
 "ppt/tags/tag3.xml": [("Zeta","1"),("ALPHA","2"),("mixedCase","3")],
}
for i in zin.infolist():
    d = zin.read(i.filename)
    if i.filename == "[Content_Types].xml":
        t = d.decode()
        add = "".join(f'<Override PartName="/{n}" ContentType="application/vnd.openxmlformats-officedocument.presentationml.tags+xml"/>' for n in tags)
        d = t.replace("</Types>", add + "</Types>").encode()
    elif i.filename == "ppt/slides/_rels/slide1.xml.rels":
        t = d.decode()
        add = "".join(f'<Relationship Id="rIdT{k+1}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/tags" Target="../tags/tag{k+1}.xml"/>' for k in range(3))
        d = t.replace("</Relationships>", add + "</Relationships>").encode()
    elif i.filename == "ppt/slides/slide1.xml":
        t = d.decode()
        assert "</p:spTree>" in t
        t = t.replace("</p:spTree>", '</p:spTree><p:custDataLst><p:tags r:id="rIdT1"/></p:custDataLst>', 1)
        # first two shapes' nvPr
        n = 0
        def sub(m):
            global n
            n += 1
            if n > 2: return m.group(0)
            body = m.group(1)
            lst = f'<p:custDataLst><p:tags r:id="rIdT{n+1}"/></p:custDataLst>'
            return f'<p:nvPr>{body}{lst}</p:nvPr>' if body is not None else m.group(0)
        t = re.sub(r'<p:nvPr>(.*?)</p:nvPr>', sub, t, flags=re.S)
        assert n >= 2, n
        d = t.encode()
    zout.writestr(i, d)
for name, items in tags.items():
    body = "".join(f'<p:tag name="{a}" val="{b}"/>' for a, b in items)
    zout.writestr(name, f'<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n<p:tagLst {P}>{body}</p:tagLst>')
zout.close()
