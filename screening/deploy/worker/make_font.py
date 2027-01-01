"""Rebuild the bundled Braille-only webfont with uv run --with fonttools make_font.py."""
from pathlib import Path
from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen

# The 0.6em x 1.2em terminal cell contains two by four 0.3em squares.
# Bottom two dots are bits 6 and 7, not part of either three-dot column.
dots = [(0, 0), (0, 1), (0, 2), (1, 0), (1, 1), (1, 2), (0, 3), (1, 3)]
font = FontBuilder(1000, isTTF=True)
cmap = {cp: f'uni{cp:04X}' for cp in range(0x2800, 0x2900)}
order = ['.notdef', *cmap.values()]
font.setupGlyphOrder(order)
font.setupCharacterMap(cmap)
glyphs = {'.notdef': TTGlyphPen(None).glyph()}
for cp, name in cmap.items():
    pen = TTGlyphPen(None)
    for bit, (col, row) in enumerate(dots):
        if not cp & (1 << bit):
            continue
        x, y = 150 + 300 * col, 750 - 300 * row
        # Eight quadratic arcs, radius 108 (1.8 on the original 5-unit grid).
        pen.moveTo((x, y + 108))
        for a, b, c, d in [(45,108,76,76),(108,45,108,0),(108,-45,76,-76),
                           (45,-108,0,-108),(-45,-108,-76,-76),(-108,-45,-108,0),
                           (-108,45,-76,76),(-45,108,0,108)]:
            pen.qCurveTo((x+a, y+b), (x+c, y+d))
        pen.closePath()
    glyphs[name] = pen.glyph()
font.setupGlyf(glyphs)
font.setupHorizontalMetrics({k: (600, getattr(g, 'xMin', 0)) for k, g in glyphs.items()})
font.setupHorizontalHeader(ascent=900, descent=-300, lineGap=0)
font.setupNameTable(dict(familyName='Calendar Dots', styleName='Regular',
                         fullName='Calendar Dots', psName='CalendarDots'))
font.setupOS2(sTypoAscender=900, sTypoDescender=-300, sTypoLineGap=0,
              usWinAscent=900, usWinDescent=300)
font.setupPost()
font.font.recalcTimestamp = False
font.font['head'].created = font.font['head'].modified = 3800000000
font.font.flavor = 'woff'
font.save(Path(__file__).with_name('dots.woff'))
