"""Render an ANSI (tmux capture-pane -e) capture or plain text file to a PNG image.

Usage: python3 scripts/ansi2png.py <input.ansi> <output.png> [title]
"""
import re
import sys

from PIL import Image, ImageDraw, ImageFont

FONT_PATH = "/System/Library/Fonts/Menlo.ttc"
FONT_SIZE = 14
CHAR_W = 8
CHAR_H = 18
PAD = 12
BG = (24, 24, 28)
FG = (208, 208, 212)

# xterm 256-color palette (first 16 approximated)
BASE16 = [
    (0, 0, 0), (204, 0, 0), (78, 154, 6), (196, 160, 0),
    (52, 101, 164), (117, 80, 123), (6, 152, 154), (211, 215, 207),
    (85, 87, 83), (239, 41, 41), (138, 226, 52), (252, 233, 79),
    (114, 159, 207), (173, 127, 168), (52, 226, 226), (238, 238, 236),
]


def xterm_color(n: int) -> tuple[int, int, int]:
    if n < 16:
        return BASE16[n]
    if n < 232:
        n -= 16
        steps = (0, 95, 135, 175, 215, 255)
        return (steps[n // 36], steps[(n // 6) % 6], steps[n % 6])
    g = 8 + (n - 232) * 10
    return (g, g, g)


SGR_RE = re.compile(r"\x1b\[([0-9;]*)m")


def parse_line(line: str):
    """Yield (text, fg, bg) runs for one line, honoring SGR codes."""
    fg, bg = FG, None
    pos = 0
    for m in SGR_RE.finditer(line):
        yield from ((line[pos:m.start()], fg, bg),)
        pos = m.end()
        codes = [int(c) for c in m.group(1).split(";") if c != ""] or [0]
        i = 0
        while i < len(codes):
            c = codes[i]
            if c == 0:
                fg, bg = FG, None
            elif c in (39,):
                fg = FG
            elif c in (49,):
                bg = None
            elif 30 <= c <= 37:
                fg = BASE16[c - 30]
            elif 40 <= c <= 47:
                bg = BASE16[c - 40]
            elif 90 <= c <= 97:
                fg = BASE16[c - 90 + 8]
            elif 100 <= c <= 107:
                bg = BASE16[c - 100 + 8]
            elif c in (38, 48):
                if i + 1 < len(codes) and codes[i + 1] == 5:
                    col = xterm_color(codes[i + 2])
                    i += 2
                    if c == 38:
                        fg = col
                    else:
                        bg = col
                elif i + 1 < len(codes) and codes[i + 1] == 2:
                    col = (codes[i + 2], codes[i + 3], codes[i + 4])
                    i += 4
                    if c == 38:
                        fg = col
                    else:
                        bg = col
            i += 1
    yield (line[pos:], fg, bg)


def strip_ansi(line: str) -> str:
    return SGR_RE.sub("", line)


def render(text: str, out_path: str):
    raw_lines = text.split("\n")
    if raw_lines and raw_lines[-1] == "":
        raw_lines = raw_lines[:-1]
    img = Image.new("RGB", (10, 10), BG)
    draw = ImageDraw.Draw(img)
    font = ImageFont.truetype(FONT_PATH, FONT_SIZE)
    width = max(int(draw.textlength(strip_ansi(l), font=font)) for l in raw_lines) + PAD * 2
    height = len(raw_lines) * CHAR_H + PAD * 2
    img = Image.new("RGB", (width, height), BG)
    draw = ImageDraw.Draw(img)
    for row, line in enumerate(raw_lines):
        x = PAD
        y = PAD + row * CHAR_H
        for chunk, fg, bg in parse_line(line):
            if not chunk:
                continue
            if bg:
                draw.rectangle(
                    [x, y, x + int(draw.textlength(chunk, font=font)) - 1, y + CHAR_H - 1],
                    fill=bg,
                )
            draw.text((x, y + 1), chunk, font=font, fill=fg)
            x += draw.textlength(chunk, font=font)
    img.save(out_path)


if __name__ == "__main__":
    src, dst = sys.argv[1], sys.argv[2]
    with open(src, encoding="utf-8", errors="replace") as f:
        content = f.read()
    render(content, dst)
    print(f"wrote {dst}")
