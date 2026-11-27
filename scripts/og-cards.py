#!/usr/bin/env python3
"""Draw the social cards (1200 x 630 PNG) in the site's look.

Near-black ground, a faint grid, a blue and a green glow, the name, one
claim, one line under it, and the page address. Fonts are rendered into
the PNG here, so the site itself loads no outside font. Run from the repo
root with any Python that has Pillow:

    python3 scripts/og-cards.py

Every card is listed in CARDS; the Rust builder maps pages to these files
in crates/site-builder/src/seo.rs (fn image_for). Keep the two in step.
"""
from PIL import Image, ImageDraw, ImageFilter, ImageFont
import math, os, sys

OUT = os.path.join(os.path.dirname(__file__), "..", "public")
W, H = 1200, 630
BG = (6, 10, 18)
CARD_BG = (12, 19, 32)
GRID = (26, 37, 54)
CYAN = (34, 211, 238)
AMBER = (251, 191, 36)
BLUE = (59, 130, 246)
GREEN = (52, 211, 153)
VIOLET = (168, 85, 247)
TEXT = (243, 246, 251)
MUTED = (163, 177, 198)
DIM = (126, 145, 171)

CARDS = [
    # file, kicker, claim (two lines max), sub line, address
    ("og.png", "AienOS",
     "Persistent machine intelligence\non a machine you own",
     "Search turned into verified understanding. Every claim carries a public receipt.",
     "www.aienos.com"),
    ("og-machine.png", "THE MACHINE",
     "Five real machines,\none verified loop",
     "A Spark, an iMac, a Pi 5, a QEMU lab and a rig. Speeds stand beside the physical ceiling only.",
     "www.aienos.com/machine/"),
    ("og-now.png", "NOW",
     "What every agent\nis doing right now",
     "The live coordination ledger: open work, settled work with evidence, decisions waiting on the operator.",
     "www.aienos.com/now/"),
    ("og-turing.png", "THE TURING",
     "A unit of verified\nexplanatory gain",
     "Net held-out explanatory compression: one operational component of machine understanding.",
     "www.aienos.com/turing/"),
    ("og-research.png", "AIEN RESEARCH",
     "Preprints, experiments\nand public evidence",
     "The Turing papers, the Crumb Doctrine, the Omega language, the doctrine. Not peer reviewed; receipts attached.",
     "www.aienos.com/research/"),
    ("og-evidence.png", "EVIDENCE",
     "Receipts over claims",
     "Every number on this site carries its environment, its gate, its date and a link to the record. Failures stay on the record.",
     "www.aienos.com/evidence/"),
    ("og-blog.png", "BLOG",
     "Research notes\nfrom the build",
     "What shipped, what the evidence says, and what remains an open question.",
     "www.aienos.com/blog/"),
    ("og-rented-vs-owned.png", "AIENOS BLOG · NOV 2026",
     "Rented Intelligence\nor Owned Compute",
     "OpenAI's $278B burn, Anthropic's $1.5T IPO, and the economics of sovereign AI.",
     "www.aienos.com/blog/"),
    ("og-blog-boot.png", "AIENOS BLOG · SERIES 02",
     "408 Hand-Written Bytes\nto Bare Silicon",
     "Six audited bootstrap rungs, pinned SHA-256 digests, and zero opaque binaries.",
     "www.aienos.com/blog/"),
    ("og-blog-gb10.png", "AIENOS BLOG · SERIES 03",
     "Driving NVIDIA GB10\nWithout CUDA",
     "Full-APU SM121 + Grace receipts, L2 cache rules, and zero NVIDIA kernel modules.",
     "www.aienos.com/blog/"),
    ("og-blog-si2.png", "AIENOS BLOG · SERIES 04",
     "Sovereign Intelligence 2.0:\nVerified vs. Unbuilt",
     "Six HOST-VERIFIED CPU pillars directly beside what remains NOT RUN or NOT BUILT YET.",
     "www.aienos.com/blog/"),
    ("og-blog-strands.png", "AIENOS BLOG · SERIES 05",
     "Helix Strands &\nZero-Tracking AI",
     "Portable ~14 MB OLLMSP01 specialist skills and a zero-cookie privacy boundary.",
     "www.aienos.com/blog/"),
    ("og-discovery.png", "SCIENTIFIC DISCOVERY",
     "The machine is never\ngiven the named answer",
     "Physics Zero, Dirac, Zeta and supersymmetry as examinations of representation discovery.",
     "www.aienos.com/discovery/"),
    ("og-philosophy.png", "PHILOSOPHY",
     "Position, not evidence",
     "The Stapleton Doctrine and the Post-LLM Case: the stance behind the machine, argued in the open.",
     "www.aienos.com/philosophy/"),
    ("og-experiments.png", "EXPERIMENTS",
     "Every experiment,\nfailures included",
     "The research ladder rendered from one canonical status source, verdicts and limits attached.",
     "www.aienos.com/experiments/"),
    ("og-still-building.png", "#STILLBUILDING",
     "If you built it with AI,\nyou built it",
     "The measured stigma against people who use AI, the concerns that are real, and how to show your work.",
     "www.aienos.com/still-building/"),
]

FONT_DIRS = ["/System/Library/Fonts/Supplemental", "/System/Library/Fonts",
             "/usr/share/fonts/truetype/dejavu", "/usr/share/fonts/truetype/liberation"]
def font(names, size):
    # Names in preference order: Arial and Menlo on macOS; on Linux, Liberation
    # Sans (Arial's metrics) and DejaVu Sans Mono (Menlo's source), so a card
    # drawn on either machine keeps the same line breaks and badge widths.
    for n in names:
        for d in FONT_DIRS:
            p = os.path.join(d, n)
            if os.path.exists(p):
                return ImageFont.truetype(p, size)
    return ImageFont.load_default(size)

BOLD = ["Arial Bold.ttf", "LiberationSans-Bold.ttf", "DejaVuSans-Bold.ttf"]
REG = ["Arial.ttf", "LiberationSans-Regular.ttf", "DejaVuSans.ttf"]
MONO = ["Menlo.ttc", "DejaVuSansMono.ttf", "LiberationMono-Regular.ttf"]

def glow(base, xy, r, color, alpha):
    layer = Image.new("RGBA", base.size, (0, 0, 0, 0))
    d = ImageDraw.Draw(layer)
    x, y = xy
    d.ellipse((x - r, y - r, x + r, y + r), fill=color + (alpha,))
    layer = layer.filter(ImageFilter.GaussianBlur(r * 0.6))
    base.alpha_composite(layer)

def wrap(draw, text, f, width):
    lines = []
    for para in text.split("\n"):
        words, cur = para.split(), ""
        for w in words:
            t = (cur + " " + w).strip()
            if draw.textlength(t, font=f) <= width:
                cur = t
            else:
                lines.append(cur); cur = w
        lines.append(cur)
    return lines

def draw_top_ribbon(d, w, h=6):
    stops = [CYAN, BLUE, AMBER, GREEN, CYAN]
    segs = len(stops) - 1
    for x in range(w):
        t = (x / max(1, w - 1)) * segs
        i = min(segs - 1, int(t))
        f = t - i
        c = tuple(int(stops[i][k] * (1 - f) + stops[i + 1][k] * f) for k in range(3))
        d.line((x, 0, x, h - 1), fill=c + (255,))

def draw_strands(base):
    layer = Image.new("RGBA", base.size, (0, 0, 0, 0))
    d = ImageDraw.Draw(layer)
    strands = [(CYAN, 0.0), (AMBER, 1.57), (BLUE, 3.14), (GREEN, 4.71)]
    cy = 585
    for col, phase in strands:
        pts = []
        for x in range(0, W + 8, 8):
            y = cy + math.sin((x / 180.0) * math.pi + phase) * 18.0
            pts.append((x, y))
        d.line(pts, fill=col + (185,), width=4, joint="curve")
    glow_layer = layer.filter(ImageFilter.GaussianBlur(6))
    base.alpha_composite(glow_layer)
    base.alpha_composite(layer)

def card(file, kicker, claim, sub, address):
    im = Image.new("RGBA", (W, H), BG + (255,))
    d = ImageDraw.Draw(im)
    for x in range(0, W, 64):
        d.line((x, 0, x, H), fill=GRID + (32,), width=1)
    for y in range(0, H, 64):
        d.line((0, y, W, y), fill=GRID + (32,), width=1)
    glow(im, (1040, 90), 340, CYAN, 55)
    glow(im, (140, 560), 300, VIOLET, 50)
    glow(im, (620, 620), 260, BLUE, 35)
    draw_strands(im)
    d = ImageDraw.Draw(im)
    draw_top_ribbon(d, W, 6)
    # Brand mark: geometric AienOS badge in Interplane deep-navy card.
    d.rounded_rectangle((80, 68, 134, 122), radius=10, outline=CYAN, width=2, fill=CARD_BG + (255,))
    d.polygon([(107, 80), (122, 110), (92, 110)], outline=CYAN, width=2)
    d.ellipse((103, 97, 111, 105), fill=GREEN)
    fk = font(MONO, 24)
    d.text((154, 82), kicker, font=fk, fill=CYAN)
    fm = font(MONO, 20)
    aw = d.textlength(address, font=fm)
    d.text((W - 80 - aw, 84), address, font=fm, fill=DIM)
    fc = font(BOLD, 62)
    lines = wrap(d, claim, fc, 1040)
    y = 178
    for ln in lines[:3]:
        d.text((80, y), ln, font=fc, fill=TEXT)
        y += 72
    fs = font(REG, 27)
    y += 18
    for ln in wrap(d, sub, fs, 1000)[:2]:
        d.text((80, y), ln, font=fs, fill=MUTED)
        y += 38
    # Badges above the 4-strand wave.
    bx = 80
    for label, col in (("Open source, Apache-2.0", GREEN), ("Alpha testing", AMBER), ("Receipts over claims", CYAN)):
        tw = d.textlength(label, font=fm)
        d.rounded_rectangle((bx, 482, bx + tw + 28, 520), radius=6, outline=col, width=1, fill=CARD_BG + (255,))
        d.text((bx + 14, 490), label, font=fm, fill=col)
        bx += tw + 42
    im.convert("RGB").save(os.path.join(OUT, file), optimize=True)
    print("wrote", file)

if __name__ == "__main__":
    for c in CARDS:
        card(*c)

def logo():
    """A 512 x 512 mark for structured data (Organization.logo wants a raster)."""
    s = 512
    im = Image.new("RGBA", (s, s), BG + (255,))
    glow(im, (420, 90), 180, CYAN, 70)
    glow(im, (90, 430), 160, VIOLET, 55)
    d = ImageDraw.Draw(im)
    draw_top_ribbon(d, s, 14)
    d.rounded_rectangle((88, 88, 424, 424), radius=48, outline=CYAN, width=10, fill=CARD_BG + (255,))
    d.polygon([(256, 148), (352, 344), (160, 344)], outline=CYAN, width=14)
    d.ellipse((232, 266, 280, 314), fill=GREEN)
    im.convert("RGB").save(os.path.join(OUT, "logo.png"), optimize=True)
    print("wrote logo.png")

if __name__ == "__main__":
    logo()
