"""Simple values: what each simple type is tried with, and the form the model writes it back in."""
import re

XSD_NS = "http://www.w3.org/2001/XMLSchema"
# How a value is written back: the integer form PowerPoint writes, by the declared simple
# type. A percent string is in thousandths of a percent unless the type counts whole
# percents; a universal measure is in EMU unless the type counts hundredths of a point
# or twips (twentieths of a point).
WHOLE_PERCENT = {"ST_GapAmount", "ST_Overlap", "ST_BubbleScale", "ST_HoleSize", "ST_SecondPieSize",
                 "ST_LblOffset", "ST_HPercent", "ST_DepthPercent", "ST_Thickness", "ST_GapAmountPercent",
                 "ST_OverlapPercent", "ST_BubbleScalePercent", "ST_HoleSizePercent", "ST_SecondPieSizePercent",
                 "ST_LblOffsetPercent", "ST_HPercentWithSymbol", "ST_DepthPercentWithSymbol", "ST_ThicknessPercent"}
HUNDREDTHS_OF_A_POINT = {"ST_TextPoint"}
TWIPS = {"ST_TwipsMeasure"}
BOOLEAN = {"boolean", "ST_OnOff"}
INTEGER_TYPES = {"int", "long", "short", "byte", "integer", "unsignedInt", "unsignedLong", "unsignedShort",
                 "unsignedByte", "nonNegativeInteger", "positiveInteger", "negativeInteger", "nonPositiveInteger"}
EMU_PER = {"in": 914400, "cm": 360000, "mm": 36000, "pt": 12700, "pc": 152400, "pi": 152400}
HUNDREDTHS_PER = {"in": 7200, "cm": 7200 / 2.54, "mm": 720 / 2.54, "pt": 100, "pc": 1200, "pi": 1200}
TWIPS_PER = {"in": 1440, "cm": 1440 / 2.54, "mm": 144 / 2.54, "pt": 20, "pc": 240, "pi": 240}


def round_half_away(x):
    return int(x + 0.5) if x >= 0 else -int(-x + 0.5)


def canonical(type_name, kinds, v):
    """The form the model writes `v` back in, for a value of the simple type `type_name`
    whose members take the lexical forms in `kinds` (`boolean`, `percent`, `measure`,
    `integer`, `other`). A union whose members are not all boolean keeps `true` as
    written."""
    if type_name in BOOLEAN or kinds == {"boolean"}:
        return {"true": "1", "on": "1", "false": "0", "off": "0"}.get(v, v)
    m = re.fullmatch(r"(-?[0-9]+(?:\.[0-9]+)?)%", v)
    if m and "percent" in kinds:
        n = float(m.group(1))
        return str(round_half_away(n if type_name in WHOLE_PERCENT else n * 1000))
    # A universal measure becomes an integer only where the type has an integer form;
    # a type that is the pattern alone (`c:pageSetup@paperWidth`) keeps its unit.
    m = re.fullmatch(r"(-?[0-9]+(?:\.[0-9]+)?)(mm|cm|in|pt|pc|pi)", v)
    if m and "measure" in kinds and "integer" in kinds:
        per = HUNDREDTHS_PER if type_name in HUNDREDTHS_OF_A_POINT else TWIPS_PER if type_name in TWIPS else EMU_PER
        return str(round_half_away(float(m.group(1)) * per[m.group(2)]))
    return v



BUILTIN = {
    "boolean": ["true", "false", "1", "0"], "string": ["x"], "token": ["x"], "normalizedString": ["x"],
    "int": ["1"], "integer": ["1"], "long": ["1"], "short": ["1"], "byte": ["1"],
    "unsignedInt": ["1"], "unsignedLong": ["1"], "unsignedShort": ["1"], "unsignedByte": ["1"],
    "nonNegativeInteger": ["1"], "positiveInteger": ["1"], "double": ["1.5"], "float": ["1.5"],
    "decimal": ["1.5"], "dateTime": ["2020-01-01T00:00:00Z"], "date": ["2020-01-01"],
    "anyURI": ["http://example.com/x"], "hexBinary": ["00"], "base64Binary": ["AAAA"],
    "NCName": ["x"], "Name": ["x"], "QName": ["x"], "ID": ["id"], "IDREF": ["id"], "language": ["en-US"],
    "anySimpleType": ["x"],
}
PATTERN_SAMPLES = ["50%", "100%", "0%", "10.5%", "{00000000-0000-0000-0000-000000000000}", "1in", "2.5cm",
                   "1", "0"]
