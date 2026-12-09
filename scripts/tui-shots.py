#!/usr/bin/env python3
"""The screenshots of the terminal interface in the docs (docs/images/tui*.png).

Runs the ignored test `shots` (src-tauri/src/tui/tests/shots.rs), which draws
screens of a demo project in ratatui's TestBackend, then paints their cells
with a monospace font (Pillow). Usage: python3 scripts/tui-shots.py
"""
import json, os, re, subprocess, sys, tempfile
from PIL import Image, ImageDraw, ImageFont

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = os.path.join(ROOT, "docs", "images")
SIZE = 16
BG, FG = (30, 30, 46), (205, 214, 244)
# The 16 colours of the terminal (a dark theme)
NAMED = {
    "Black": (69, 71, 90), "Red": (243, 139, 168), "Green": (166, 227, 161), "Yellow": (249, 226, 175),
    "Blue": (137, 180, 250), "Magenta": (203, 166, 247), "Cyan": (137, 220, 235), "Gray": (186, 194, 222),
    "DarkGray": (108, 112, 134), "LightRed": (243, 139, 168), "LightGreen": (166, 227, 161),
    "LightYellow": (249, 226, 175), "LightBlue": (137, 180, 250), "LightMagenta": (245, 194, 231),
    "LightCyan": (148, 226, 213), "White": (205, 214, 244),
}
BOLD, DIM, ITALIC, UNDERLINED, REVERSED, CROSSED = 1, 2, 4, 8, 64, 256


FAMILY = "JetBrainsMono Nerd Font Mono"
# The lines of the box drawing characters: which of left, right, up, down each joins
BOX = {"─": "lr", "│": "ud", "┌": "rd", "┐": "ld", "└": "ru", "┘": "lu", "├": "udr", "┤": "udl", "┬": "lrd", "┴": "lru", "┼": "lrud"}


def fc(*args):
    return subprocess.run(["fc-match" if args[0] != "list" else "fc-list", *args[1:]], capture_output=True, text=True).stdout


def font(style):
    """A monospace font: JetBrains Mono when installed, else the default one."""
    path = fc("match", "-f", "%{file}", f"{FAMILY}:style={style}") or fc("match", "-f", "%{file}", f"monospace:style={style}")
    if not path:
        sys.exit("no monospace font (fc-match)")
    return ImageFont.truetype(path, SIZE)


FALLBACK = {}


def fallback(ch, f):
    """The font `f`, or one holding `ch` when `f` does not (⎇ in some fonts)."""
    if ord(ch) < 0x2000:
        return f
    if ch not in FALLBACK:
        covered = fc("list", f"{FAMILY}:charset={ord(ch):x}", "file").strip()
        path = None if covered else fc("match", "-f", "%{file}", f"monospace:charset={ord(ch):x}")
        FALLBACK[ch] = ImageFont.truetype(path, SIZE) if path else None
    return FALLBACK[ch] or f


def colour(name, default):
    if name == "Reset":
        return default
    if m := re.fullmatch(r"Rgb\((\d+), (\d+), (\d+)\)", name):
        return tuple(int(v) for v in m.groups())
    return NAMED.get(name, default)


def paint(cells, path, fonts):
    w, h = round(fonts[0].getlength("M")), round(SIZE * 1.3)
    pad = 12
    img = Image.new("RGB", (len(cells[0]) * w + 2 * pad, len(cells) * h + 2 * pad), BG)
    d = ImageDraw.Draw(img)
    for y, row in enumerate(cells):
        for x, (sym, fg, bg, mods) in enumerate(row):
            fg, bg = colour(fg, FG), colour(bg, BG)
            if mods & REVERSED:
                fg, bg = bg, fg
            if mods & DIM:
                fg = tuple((c + b) // 2 for c, b in zip(fg, BG))
            px, py = pad + x * w, pad + y * h
            if bg != BG:
                d.rectangle([px, py, px + w - 1, py + h - 1], fill=bg)
            if sym in BOX:
                cx, cy = px + w // 2, py + h // 2
                for side in BOX[sym]:
                    end = {"l": (px, cy), "r": (px + w, cy), "u": (cx, py), "d": (cx, py + h)}[side]
                    d.line([(cx, cy), end], fill=fg)
            elif sym == "█":
                d.rectangle([px, py, px + w - 1, py + h - 1], fill=fg)
            elif sym.strip():
                f = fonts[(1 if mods & BOLD else 0) + (2 if mods & ITALIC else 0)]
                d.text((px, py + (h - SIZE) // 2 - 1), sym, font=fallback(sym[0], f), fill=fg)
            if mods & UNDERLINED:
                d.line([px, py + h - 3, px + w, py + h - 3], fill=fg)
            if mods & CROSSED:
                d.line([px, py + h // 2, px + w, py + h // 2], fill=fg)
    img.save(path, optimize=True)


def main():
    fonts = [font(s) for s in ("Regular", "Bold", "Italic", "Bold Italic")]
    with tempfile.TemporaryDirectory() as tmp:
        subprocess.run(["cargo", "test", "-q", "-p", "orgamnesia", "--lib", "shots", "--", "--ignored"],
                       cwd=ROOT, env={**os.environ, "SHOTS_DIR": tmp}, check=True)
        for name in sorted(os.listdir(tmp)):
            with open(os.path.join(tmp, name)) as f:
                cells = json.load(f)
            out = os.path.join(OUT, name.replace(".json", ".png"))
            paint(cells, out, fonts)
            print(out)


if __name__ == "__main__":
    main()
