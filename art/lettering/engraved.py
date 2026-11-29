"""Generate the command-key capitals. Run with fonttools and shapely installed."""

from pathlib import Path

from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen
from shapely import LineString, unary_union
from shapely.geometry.polygon import orient

# Centerlines in cutter coordinates, with the baseline at y=16.
# Multiple passes through one letter fuse into the same groove.
PATHS = {
    "A": "1,16 1,7 5,2 9,2 13,7 13,16;1,10 13,10",
    "B": "1,2 10,2 13,5 13,7 11,9 1,9;1,2 1,16 10,16 13,13 13,11 11,9",
    "C": "12,2 4,2 1,5 1,13 4,16 12,16",
    "D": "1,2 9,2 13,6 13,12 9,16 1,16 1,2",
    "E": "13,2 1,2 1,16 13,16;1,9 11,9",
    "F": "1,16 1,2 13,2;1,9 11,9",
    "G": "13,2 4,2 1,5 1,13 4,16 13,16 13,9 8,9",
    "H": "1,2 1,16;13,2 13,16;1,9 13,9",
    "I": "1,2 7,2;4,2 4,16;1,16 7,16",
    "J": "1,13 4,16 9,16 12,13 12,2",
    "K": "1,2 1,16;12,2 4,9 13,16",
    "L": "1,2 1,16 12,16",
    "M": "1,16 1,2 8,10 15,2 15,16",
    "N": "1,16 1,2 13,16 13,2",
    "O": "4,2 10,2 13,5 13,13 10,16 4,16 1,13 1,5 4,2",
    "P": "1,16 1,2 10,2 13,5 13,8 10,11 1,11",
    "Q": "4,2 10,2 13,5 13,13 10,16 4,16 1,13 1,5 4,2;9,12 15,18",
    "R": "1,16 1,2 10,2 13,5 13,7 10,10 1,10;7,10 13,16",
    "S": "13,2 4,2 1,5 1,7 3,9 11,9 13,11 13,13 10,16 1,16",
    "T": "1,2 15,2;8,2 8,16",
    "U": "1,2 1,13 4,16 10,16 13,13 13,2",
    "V": "1,2 6,16 9,16 14,2",
    "W": "1,2 4,16 7,16 10,8 13,16 16,16 19,2",
    "X": "1,2 13,16;13,2 1,16",
    "Y": "1,2 7,9 13,2;7,9 7,16",
    "Z": "1,2 13,2 13,4 1,14 1,16 13,16",
    "0": "4,2 9,2 12,5 12,13 9,16 4,16 1,13 1,5 4,2",
    "1": "1,5 5,2 5,16;1,16 9,16",
    "2": "1,4 3,2 10,2 13,5 13,7 1,14 1,16 13,16",
    "3": "1,2 10,2 13,5 13,7 10,9 5,9;10,9 13,11 13,13 10,16 1,16",
    "4": "10,2 1,11 1,12 14,12;11,2 11,16",
    "5": "13,2 1,2 1,9 10,9 13,12 13,13 10,16 1,16",
    "6": "12,2 4,2 1,5 1,13 4,16 10,16 13,13 13,11 10,9 1,9",
    "7": "1,2 13,2 13,4 5,16",
    "8": "4,2 10,2 13,5 13,7 10,9 4,9 1,7 1,5 4,2;4,9 1,11 1,13 4,16 10,16 13,13 13,11 10,9",
    "9": "1,16 9,16 12,13 12,5 9,2 4,2 1,5 1,7 4,10 12,10",
}


def outline(paths):
    strokes = []
    for path in paths.split(";"):
        pts = [tuple(map(float, item.split(","))) for item in path.split()]
        strokes.append(
            LineString(pts).buffer(2.05, cap_style="square", join_style="bevel")
        )
    return unary_union(strokes)


def glyph(shape):
    pen = TTGlyphPen(None)
    left = shape.bounds[0]
    for part in getattr(shape, "geoms", [shape]):
        part = orient(part, sign=1)
        for ring in [part.exterior, *part.interiors]:
            pts = [
                (round((x - left + 1.1) * 36), round((18 - y) * 36))
                for x, y in ring.coords[:-1]
            ]
            pen.moveTo(pts[0])
            for pt in pts[1:]:
                pen.lineTo(pt)
            pen.closePath()
    return pen.glyph(), (round((shape.bounds[2] - left + 3) * 36), 40)


def main():
    name = "Antares Engraved"
    blanks = TTGlyphPen(None).glyph()
    glyphs = {".notdef": blanks, "space": blanks}
    metrics = {".notdef": (425, 0), "space": (250, 0)}
    cmap = {32: "space"}
    for char, path in PATHS.items():
        key = "uni%04X" % ord(char)
        glyphs[key], metrics[key] = glyph(outline(path))
        cmap[ord(char)] = key
    font = FontBuilder(1000, isTTF=True)
    font.setupGlyphOrder(list(glyphs))
    font.setupCharacterMap(cmap)
    font.setupGlyf(glyphs)
    font.setupHorizontalMetrics(metrics)
    font.setupHorizontalHeader(ascent=820, descent=-180)
    font.setupNameTable(
        {
            "familyName": name,
            "styleName": "Regular",
            "psName": "AntaresEngraved",
            "fullName": name,
            "uniqueFontIdentifier": name + " 1",
        }
    )
    font.setupOS2(
        sTypoAscender=820, sTypoDescender=-180, usWinAscent=820, usWinDescent=180
    )
    font.setupPost()
    font.font["head"].created = font.font["head"].modified = 3850070400
    font.save(
        Path(__file__).resolve().parents[2]
        / "crates/antares-app/assets/fonts/AntaresEngraved.ttf"
    )


if __name__ == "__main__":
    main()
