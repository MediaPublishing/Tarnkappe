"""Inspect the synthetic export independently of the macOS rendering code."""
from pathlib import Path
import re
import subprocess
import sys
from PIL import Image
from pypdf import PdfReader

root = Path(sys.argv[1])
source = root / "sample.pdf"
output = root / "clean.pdf"

def run(*args):
    return subprocess.check_output(args, stderr=subprocess.PIPE).decode().strip()

original = PdfReader(source)
assert original.attachments and original.get_fields() and original.metadata.author == "AUTHORVALUE43"
before = run("pdftotext", source, "-")
assert "geheim@example.org" in before and "GHOSTVALUE75122" in before
assert "rotate@example.org" in before
assert "SCANPRIVATE" in run("tesseract",root/"sheet.png","stdout","--psm","6")
after = PdfReader(output, strict=True)
raw = output.read_bytes()
assert raw.count(b"%%EOF") == 1
assert len(after.pages) == 3
assert not after.attachments and not after.get_fields() and not after.metadata
assert set(after.trailer.keys()) == {"/Size", "/Root"}
assert set(after.root_object.keys()) == {"/Type", "/Pages"}
assert after.trailer["/Size"] == 12
assert len(after.xref[0]) == 11
assert not run("pdftotext",output,"-")
assert run("pdfdetach","-list",output).startswith("0 embedded")
run("pdfimages","-png",output,root/"extracted")
run("pdftoppm","-png","-r","72",output,root/"view")
# Interior windows independently specified from the source layout in pixels.
regions = [[(375,299,703,337),(518,603,980,641),(521,716,818,745)],
           [(150,520,911,595)],[(445,145,487,701)]]
for i, page in enumerate(after.pages):
    assert not page.extract_text()
    assert set(page.keys()) == {"/Type", "/Parent", "/MediaBox", "/Resources", "/Contents"}
    assert set(page["/Resources"]) == {"/XObject"}
    objects = page["/Resources"]["/XObject"]
    assert list(objects.keys()) == ["/P"]
    raster = objects["/P"]
    assert raster["/Subtype"] == "/Image" and raster["/Filter"] == "/FlateDecode"
    assert set(raster.keys()) == {"/Type","/Subtype","/Width","/Height","/ColorSpace","/BitsPerComponent","/Filter"}
    assert raster["/ColorSpace"] == "/DeviceRGB"
    assert [op for _,op in page.get_contents().operations] == [b"q", b"cm", b"Do", b"Q"]
    image = root / f"extracted-{i:03}.png"
    pixels = Image.open(image).convert("RGB")
    assert pixels.tobytes() == raster.get_data()
    for box in regions[i]:
        assert pixels.crop(box).getextrema() == ((0,0),)*3, (i, box)
    text = run("tesseract",image,"stdout","--psm","6")
    assert not re.search(r"geheim|Schneider|2345678|8724365|SCANPRIVATE|example|GHOSTVALUE|FIELDVALUE",text,re.I)
    if i == 0: assert "Unterlagen" in text
    if i == 1: assert "PUBLICSCAN" in text
    print(f"Page {i+1}: {pixels.size}, one opaque RGB image. All tested regions black. No text or annotations.")
for marker in (b"FIELDSECRET",b"ATTACHMENTVALUE",b"AUTHORVALUE",b"GHOSTVALUE",b"LINKVALUE",b"COMMENTVALUE",b"geheim@",b"SCANPRIVATE"):
    assert marker not in raw
print("PASS: original positive controls, full object inventory, image extraction, RGB checks, Poppler text, OCR, forms, metadata and attachments.")
