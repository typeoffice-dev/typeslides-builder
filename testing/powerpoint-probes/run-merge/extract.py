"""Print each text box of slide 1 of a saved probe deck with the runs PowerPoint wrote.

    python3 -I extract.py <saved.pptx>
"""
import re
import sys
import zipfile

xml = zipfile.ZipFile(sys.argv[1]).read("ppt/slides/slide1.xml").decode()
for name, body in re.findall(r'<p:cNvPr id="\d+" name="([^"]*)".*?<p:txBody>(.*?)</p:txBody>', xml):
    runs = re.findall(r"<a:r>(.*?)</a:r>", body)
    print(name, len(runs), " | ".join(re.sub(r"<a:t>(.*?)</a:t>", r"[\1]", r) for r in runs))
