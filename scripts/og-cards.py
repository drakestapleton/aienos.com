#!/usr/bin/env python3
"""Draw the social cards (1200 x 630 PNG) in the Silicon Instrument Panel look.

Matte obsidian ground (#07090d), subtle 48px precision instrument grid,
obsidian surface badges (#111722), semantic 4-strand palette (#22d3ee,
#f59e0b, #818cf8, #34d399), crisp sans/mono typography, and a 4-column
telemetry strip on the homepage card. Fonts are rendered into the PNG here
so the site itself loads zero external fonts. Run from repo root:

    python3 scripts/og-cards.py

Every card is listed in CARDS; the Rust builder maps pages to these files
in crates/site-builder/src/seo.rs (fn image_for) and om/site/pages.json.
Keep all three in step, and bump OG_IMAGE_VERSION / srimgver when redrawn.
"""
from PIL import Image, ImageDraw, ImageFilter, ImageFont
import math, os

OUT = os.path.join(os.path.dirname(__file__), "..", "public")
W, H = 1200, 630

# Silicon Instrument Panel canonical obsidian palette (matches om/site/css.om)
BG = (7, 9, 13)            # #07090d
SURFACE = (12, 16, 23)     # #0c1017
CARD_BG = (17, 23, 34)     # #111722
BORDER = (30, 41, 59)      # #1e293b
BORDER_HI = (41, 53, 72)   # #293548
GRID = (148, 163, 184)     # #94a3b8 (low alpha)

STRAND_A = (34, 211, 238)  # #22d3ee cyan
ACCENT = (56, 189, 248)    # #38bdf8 precision cyan
STRAND_B = (245, 158, 11)  # #f59e0b amber
STRAND_C = (129, 140, 248) # #818cf8 indigo
STRAND_D = (52, 211, 153)  # #34d399 phosphor green

TEXT = (241, 245, 249)     # #f1f5f9
MUTED = (148, 163, 184)    # #94a3b8
DIM = (133, 151, 176)      # #8597b0

HOME_TELEMETRY = [
    ("OMSC01 CAPSULES", "633 .omp", "576/576 Owl + 21 neg_ctrl_*", STRAND_A),
    ("GB10 SM121", "991.23 TF", "Zero-CUDA OMMA · XID=0", STRAND_B),
    ("REFLEX LOOP", "5.8 microsec", "p50 bare silicon · INV-1..9", STRAND_C),
    ("EPISTEMIC FLOOR", "0 sorry", "0 native_decide · rc=61", STRAND_D),
]

CARDS = [
    # file, kicker, claim (two lines max), sub line, address
    ("og.png", "AIENOS · SILICON INSTRUMENT PANEL",
     "Omega: the language\nof intelligence.",
     "Deterministic self-play habitat for AI agents on bare silicon. Zero tracking, nothing for sale.",
     "www.aienos.com"),
    ("og-machine.png", "THE MACHINE · SILICON INSTRUMENT PANEL",
     "Five real machines,\none verified loop.",
     "DGX Spark GB10, iMac, Pi 5, QEMU lab, and rig. Measured numbers stand beside the physical ceiling only.",
     "www.aienos.com/machine/"),
    ("og-now.png", "NOW · LIVE COORDINATION",
     "What every agent\nis doing right now.",
     "Live coordination ledger: open work, settled work with SHA-256 evidence, and operator gates.",
     "www.aienos.com/now/"),
    ("og-turing.png", "THE TURING · EXPLANATORY GAIN",
     "A unit of verified\nexplanatory gain.",
     "Net held-out explanatory compression: one operational component of machine understanding.",
     "www.aienos.com/turing/"),
    ("og-research.png", "AIEN RESEARCH · PREPRINTS",
     "Preprints, capsules\nand public receipts.",
     "576/576 Owl OMSC01 capsules, the Turing papers, Crumb Doctrine, and Omega specs with public witnesses.",
     "www.aienos.com/research/"),
    ("og-evidence.png", "EVIDENCE · EPISTEMIC FLOOR",
     "Receipts over claims.",
     "Every number carries its hardware scope, gate, ISO date, and forge link. Failures stay on the record.",
     "www.aienos.com/evidence/"),
    ("og-blog.png", "AIENOS BLOG · FIELD NOTES",
     "Research notes\nfrom bare silicon.",
     "What shipped, what the receipts verify, and every boundary that remains OPEN or NOT BUILT YET.",
     "www.aienos.com/blog/"),
    ("og-rented-vs-owned.png", "AIENOS BLOG · NOV 2026",
     "Rented Intelligence\nor Owned Compute.",
     "The economics of rented corporate APIs beside sovereign bare-silicon infrastructure you own.",
     "www.aienos.com/blog/"),
    ("og-blog-boot.png", "AIENOS BLOG · SERIES 02",
     "408 Hand-Written Bytes\nto Bare Silicon.",
     "Six audited bootstrap rungs, pinned SHA-256 digests, and a < 4 KiB ORESSD01 seed crystal.",
     "www.aienos.com/blog/"),
    ("og-blog-gb10.png", "AIENOS BLOG · SERIES 03",
     "Driving NVIDIA GB10\nWithout CUDA.",
     "Pure-Omega SM121 + Grace receipts (991.23 TFLOP/s, XID_DELTA=0), L2 rules, and zero NVIDIA kernel modules.",
     "www.aienos.com/blog/"),
    ("og-blog-si2.png", "AIENOS BLOG · SERIES 04",
     "Sovereign Intelligence 2.0:\nVerified vs. Unbuilt.",
     "Six HOST-VERIFIED CPU pillars directly beside what remains NOT RUN or NOT BUILT YET.",
     "www.aienos.com/blog/"),
    ("og-blog-strands.png", "AIENOS BLOG · SERIES 05",
     "Helix Strands &\nZero-Tracking AI.",
     "Portable ~14 MB OLLMSP01 specialist skills and a strict zero-cookie, zero-tracker boundary.",
     "www.aienos.com/blog/"),
    ("og-blog-good.png", "AIENOS BLOG · ENGINEERING NOTE",
     "I Do Not Settle\nfor Good Enough.",
     "H200 105.458 tok/s, Spark GB10 52.18 tok/s and 6.05 s TTFT, and zero-cap tile physics.",
     "www.aienos.com/blog/never-good-enough/"),
    ("og-discovery.png", "SCIENTIFIC DISCOVERY",
     "The machine is never\ngiven the named answer.",
     "Physics Zero, Dirac, Zeta, and supersymmetry as examinations of representation discovery.",
     "www.aienos.com/discovery/"),
    ("og-philosophy.png", "PHILOSOPHY · STANCE",
     "Position, not evidence.",
     "The Stapleton Doctrine and the Post-LLM Case: the engineering stance argued in the open.",
     "www.aienos.com/philosophy/"),
    ("og-experiments.png", "EXPERIMENTS · RECEIPT LEDGER",
     "Every experiment,\nfailures included.",
     "The full research ladder rendered from one canonical status source, verdicts and limits attached.",
     "www.aienos.com/experiments/"),
    ("og-still-building.png", "#STILLBUILDING",
     "If you built it with AI,\nyou built it.",
     "The measured stigma against people who use AI, the real engineering risks, and how to show receipts.",
     "www.aienos.com/still-building/"),
]

FONT_DIRS = [
    "/System/Library/Fonts/Supplemental",
    "/System/Library/Fonts",
    "/usr/share/fonts/truetype/dejavu",
    "/usr/share/fonts/truetype/liberation",
]

def font(names, size):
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
    layer = layer.filter(ImageFilter.GaussianBlur(r * 0.65))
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
                if cur:
                    lines.append(cur)
                cur = w
        lines.append(cur)
    return lines

def draw_top_ribbon(d, w, h=4):
    stops = [STRAND_A, ACCENT, STRAND_C, STRAND_D, STRAND_B]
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
    strands = [(STRAND_A, 0.0), (STRAND_B, 1.57), (STRAND_C, 3.14), (STRAND_D, 4.71)]
    cy = 594
    for col, phase in strands:
        pts = []
        for x in range(0, W + 8, 8):
            y = cy + math.sin((x / 200.0) * math.pi + phase) * 14.0
            pts.append((x, y))
        d.line(pts, fill=col + (175,), width=3, joint="curve")
    glow_layer = layer.filter(ImageFilter.GaussianBlur(4))
    base.alpha_composite(glow_layer)
    base.alpha_composite(layer)

def draw_instrument_grid(base):
    grid = Image.new("RGBA", base.size, (0, 0, 0, 0))
    gd = ImageDraw.Draw(grid)
    for x in range(0, W, 48):
        gd.line((x, 0, x, H), fill=GRID + (16,), width=1)
    for y in range(0, H, 48):
        gd.line((0, y, W, y), fill=GRID + (16,), width=1)
    # Subtle outer instrument frame hairlines
    gd.rectangle((36, 32, W - 36, H - 56), outline=BORDER + (170,), width=1)
    base.alpha_composite(grid)

def card(file, kicker, claim, sub, address):
    im = Image.new("RGBA", (W, H), BG + (255,))
    draw_instrument_grid(im)
    # Restrained matte optical accents (no neon purple wash)
    glow(im, (1060, 70), 320, ACCENT, 26)
    glow(im, (130, 560), 260, STRAND_D, 18)
    draw_strands(im)

    d = ImageDraw.Draw(im)
    draw_top_ribbon(d, W, 4)

    # Geometric AienOS badge in matte obsidian card
    d.rounded_rectangle((72, 60, 122, 110), radius=8, outline=STRAND_A, width=2, fill=CARD_BG + (255,))
    d.polygon([(97, 71), (111, 99), (83, 99)], outline=STRAND_A, width=2)
    d.ellipse((93, 87, 101, 95), fill=STRAND_D)

    # Live status dot + kicker
    d.ellipse((142, 80, 150, 88), fill=STRAND_D)
    fk = font(MONO, 19)
    d.text((160, 73), kicker, font=fk, fill=ACCENT)

    fm = font(MONO, 18)
    aw = d.textlength(address, font=fm)
    d.text((W - 72 - aw, 74), address, font=fm, fill=DIM)

    # Subtle separator hairline under header bar
    d.line((72, 128, W - 72, 128), fill=BORDER + (255,), width=1)

    is_home = (file == "og.png")
    fc = font(BOLD, 58 if is_home else 60)
    lines = wrap(d, claim, fc, 1056)
    y = 152 if is_home else 166
    for ln in lines[:3]:
        d.text((72, y), ln, font=fc, fill=TEXT)
        y += 66 if is_home else 70

    fs = font(REG, 24 if is_home else 26)
    y += 12 if is_home else 16
    for ln in wrap(d, sub, fs, 1040)[:2]:
        d.text((72, y), ln, font=fs, fill=MUTED)
        y += 34 if is_home else 36

    if is_home:
        # 4-card Silicon Instrument Panel telemetry strip
        gap = 16
        cw = (W - 144 - gap * 3) // 4
        cy0, cy1 = 420, 544
        ftag = font(MONO, 13)
        fval = font(BOLD, 28)
        fsub = font(MONO, 13)
        for idx, (tag, val, note, col) in enumerate(HOME_TELEMETRY):
            x0 = 72 + idx * (cw + gap)
            x1 = x0 + cw
            d.rounded_rectangle((x0, cy0, x1, cy1), radius=8, outline=BORDER_HI, width=1, fill=CARD_BG + (255,))
            d.line((x0 + 4, cy0 + 1, x1 - 4, cy0 + 1), fill=col + (255,), width=3)
            d.text((x0 + 16, cy0 + 16), tag, font=ftag, fill=DIM)
            val_col = STRAND_D if tag == "EPISTEMIC FLOOR" else TEXT
            d.text((x0 + 16, cy0 + 42), val, font=fval, fill=val_col)
            d.text((x0 + 16, cy0 + 88), note, font=fsub, fill=MUTED)
    else:
        bx = 72
        fb = font(MONO, 17)
        for label, col in (
            ("Apache-2.0 WITH LLVM-exception", STRAND_D),
            ("Zero tracking", ACCENT),
            ("Receipts over claims", STRAND_C),
        ):
            tw = d.textlength(label, font=fb)
            d.rounded_rectangle((bx, 480, bx + tw + 28, 520), radius=6, outline=col, width=1, fill=CARD_BG + (255,))
            d.text((bx + 14, 490), label, font=fb, fill=col)
            bx += tw + 40

    im.convert("RGB").save(os.path.join(OUT, file), optimize=True)
    sz = os.path.getsize(os.path.join(OUT, file))
    print(f"wrote {file} ({sz:,} bytes)")

def logo():
    """A 512 x 512 mark for structured data (Organization.logo wants a raster)."""
    s = 512
    im = Image.new("RGBA", (s, s), BG + (255,))
    glow(im, (410, 90), 170, ACCENT, 34)
    glow(im, (95, 425), 140, STRAND_D, 24)
    d = ImageDraw.Draw(im)
    draw_top_ribbon(d, s, 10)
    d.rounded_rectangle((84, 84, 428, 428), radius=42, outline=STRAND_A, width=10, fill=CARD_BG + (255,))
    d.polygon([(256, 146), (354, 344), (158, 344)], outline=STRAND_A, width=14)
    d.ellipse((232, 266, 280, 314), fill=STRAND_D)
    im.convert("RGB").save(os.path.join(OUT, "logo.png"), optimize=True)
    sz = os.path.getsize(os.path.join(OUT, "logo.png"))
    print(f"wrote logo.png ({sz:,} bytes)")

if __name__ == "__main__":
    for c in CARDS:
        card(*c)
    logo()
