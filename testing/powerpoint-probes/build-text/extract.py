"""Print the shapes slide 1 of a saved probe deck animates and its build list, each entry with
its shape's name.

    python3 -I extract.py <saved.pptx>
"""
import re
import sys
import zipfile

xml = zipfile.ZipFile(sys.argv[1]).read("ppt/slides/slide1.xml").decode()
names = dict(re.findall(r'<p:cNvPr id="(\d+)" name="([^"]*)"', xml))
targets = re.findall(r'<p:spTgt spid="(\d+)"', xml)
print("effects:", " ".join(names.get(t, t) for t in dict.fromkeys(targets)))
for entry in re.findall(r"<p:bld(?:P|Graphic)\b[^>]*>", xml):
    spid = re.search(r'spid="(\d+)"', entry).group(1)
    print(names.get(spid, spid), re.sub(r'\s*spid="\d+"', "", entry))
