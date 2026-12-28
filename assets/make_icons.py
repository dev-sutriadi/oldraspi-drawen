#!/usr/bin/env python3
"""Icon of Ruztpi Drawen: original artwork on a 32x32 grid, in the colours of the other
Ruztpi applications. A whiteboard with a highlighter line and a pen. Needs cairosvg and Pillow."""
import io, os
import cairosvg
from PIL import Image

INK = '#3a1020'; RED = '#b8143c'; PINK = '#ec5a80'; CREAM = '#fff3dc'; TAN = '#e0c8a8'
BLUE = '#1456a0'; YELLOW = '#ffd24a'

def path(d, fill, stroke=INK, width=2):
    return f'<path d="{d}" fill="{fill}" stroke="{stroke}" stroke-width="{width}" stroke-linejoin="round" stroke-linecap="round"/>'

BODY = (
    # The board.
    f'<rect x="1" y="4" width="28" height="25" rx="3" fill="{INK}"/><rect x="3" y="6" width="24" height="21" rx="1" fill="#ffffff"/>'
    # A highlighter stripe and a handwritten line over it.
    + path('M7 22H21', 'none', YELLOW, 5)
    + path('M6 18C8 11 11 10 12 13C13 16 10 20 13 20C16 20 17 14 20 14', 'none', BLUE, 2.4)
    # The stylus.
    + path('M26.5 2L30 5.500L19 17L14.5 19L16 14Z', RED, width=1.8)
    + path('M16 14L19 17L14.5 19Z', TAN, width=1.4)
    + path('M26 5.500L20 12', 'none', PINK, 1.4)
)

here = os.path.dirname(os.path.abspath(__file__))
svg = f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32" width="32" height="32">{BODY}</svg>\n'
open(f'{here}/ruztpi-drawen.svg', 'w').write(svg)
for n in (16, 32, 48):
    png = cairosvg.svg2png(bytestring=svg.encode(), output_width=n, output_height=n)
    open(f'{here}/ruztpi-drawen-{n}.png', 'wb').write(png)
    if n < 48:
        rgba = Image.open(io.BytesIO(png)).convert('RGBA').tobytes()
        argb = bytearray(rgba)
        argb[0::4], argb[2::4] = rgba[2::4], rgba[0::4]
        open(f'{here}/icon-{n}.argb', 'wb').write(argb)
        if n == 16:
            # The Start menu of rdesk reads this from <data dir>/rdesk/icons.
            open(f'{here}/ruztpi-drawen.argb', 'wb').write(argb)
