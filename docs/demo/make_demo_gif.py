#!/usr/bin/env python3
"""Render docs/demo.gif: a terminal walkthrough of pr-verification-report on real examples.

Dev-only helper (needs Pillow and Menlo on macOS, or pass --font). The numbers and
verdicts come directly from examples/csv-export/{before-fix,after-fix,all-pass}.

    python3 docs/demo/make_demo_gif.py [--out docs/demo.gif] [--font /path/to/mono.ttf]
"""
import argparse
import os

from PIL import Image, ImageDraw, ImageFont

W, H = 960, 490
PAD = 28
BG = (13, 17, 23)
CHROME = (22, 27, 34)
CARD = (20, 26, 35)
BORDER = (48, 54, 61)
FG = (230, 237, 243)
DIM = (125, 133, 144)
GREEN = (63, 185, 80)
YELLOW = (227, 179, 65)
RED = (248, 81, 73)
BLUE = (88, 166, 255)
CYAN = (121, 192, 255)
WHITE = (255, 255, 255)

ap = argparse.ArgumentParser()
ap.add_argument("--out", default=os.path.join(os.path.dirname(__file__), "..", "demo.gif"))
ap.add_argument("--font", default="/System/Library/Fonts/Menlo.ttc")
args = ap.parse_args()

F = ImageFont.truetype(args.font, 15, index=0)
FB = ImageFont.truetype(args.font, 15, index=1)
FS = ImageFont.truetype(args.font, 13, index=0)
FH = ImageFont.truetype(args.font, 19, index=1)
LH = 24

frames, durations = [], []


def base(title="pr-verification-report — examples/csv-export"):
    im = Image.new("RGB", (W, H), BG)
    d = ImageDraw.Draw(im)
    d.rectangle([0, 0, W, 36], fill=CHROME)
    d.line([(0, 36), (W, 36)], fill=BORDER, width=1)
    for i, c in enumerate([(255, 95, 86), (255, 189, 46), (39, 201, 63)]):
        d.ellipse([16 + i * 22, 12, 28 + i * 22, 24], fill=c)
    tw = d.textlength(title, font=FS)
    d.text(((W - tw) / 2, 11), title, font=FS, fill=DIM)
    return im, d


def draw_badge(d, x, y, text, fg, bg_rgb):
    tw = d.textlength(text, font=FB)
    pad_x = 10
    d.rounded_rectangle([x, y, x + tw + pad_x * 2, y + 26], radius=6, fill=bg_rgb, outline=fg, width=1)
    d.text((x + pad_x, y + 4), text, font=FB, fill=fg)
    return x + tw + pad_x * 2 + 12


def draw_lines(d, lines, y0=54):
    y = y0
    for segs in lines:
        x = PAD
        for text, color, bold in segs:
            font = FB if bold else F
            d.text((x, y), text, font=font, fill=color)
            x += d.textlength(text, font=font)
        y += LH
    return y


def draw_table(d, y0, rows):
    # columns: Check, AI claim, Record, Status, Evidence
    cols = [PAD + 10, 294, 398, 508, 628]
    headers = ["CHECK", "AI CLAIM", "RECORD", "STATUS", "EVIDENCE"]
    d.rounded_rectangle([PAD, y0, W - PAD, y0 + 28 + len(rows) * 28 + 8], radius=8, fill=CARD, outline=BORDER, width=1)
    for cx, h in zip(cols, headers):
        d.text((cx, y0 + 7), h, font=FS, fill=DIM)
    d.line([(PAD + 1, y0 + 28), (W - PAD - 1, y0 + 28)], fill=BORDER, width=1)
    y = y0 + 35
    for check, claim, rec, status, st_col, ev in rows:
        d.text((cols[0], y), check, font=F, fill=FG)
        d.text((cols[1], y), claim, font=F, fill=CYAN if claim == "ran" else DIM)
        d.text((cols[2], y), rec, font=F, fill=DIM)
        d.text((cols[3], y), status, font=FB if st_col != GREEN else F, fill=st_col)
        d.text((cols[4], y), ev, font=FS, fill=FG if st_col != DIM else DIM)
        y += 28
    return y + 12


def add(im, ms):
    frames.append(im.convert("P", palette=Image.ADAPTIVE, colors=128))
    durations.append(ms)


def render_scene(cmd_scenario, badge_text, badge_fg, badge_bg, summary, owner_label, owner_text, rows, footer, exit_code, exit_col, include_prompt_first=True):
    # Frame 1: command typed
    if include_prompt_first:
        im, d = base()
        draw_lines(d, [
            [("$ ", GREEN, True), ("pr-verification-report --policy policy.json \\", FG, False)],
            [("    --context ", FG, False), (f"{cmd_scenario}/context.json", CYAN, True), (" --results ", FG, False), (f"{cmd_scenario}/results", CYAN, True)],
        ])
        add(im, 750)

    # Frame 2: full verdict + table
    im, d = base()
    y = draw_lines(d, [
        [("$ ", GREEN, True), ("pr-verification-report --policy policy.json \\", FG, False)],
        [("    --context ", FG, False), (f"{cmd_scenario}/context.json", CYAN, True), (" --results ", FG, False), (f"{cmd_scenario}/results", CYAN, True)],
    ])
    y += 10
    nx = draw_badge(d, PAD, y, badge_text, badge_fg, badge_bg)
    d.text((nx, y + 4), summary, font=FB, fill=WHITE)
    y += 38

    # Next owner box
    d.rounded_rectangle([PAD, y, W - PAD, y + 44], radius=6, fill=(22, 29, 39), outline=badge_fg, width=1)
    d.text((PAD + 12, y + 12), owner_label, font=FB, fill=badge_fg)
    ow = d.textlength(owner_label + "  ", font=FB)
    d.text((PAD + 12 + ow, y + 12), owner_text, font=F, fill=FG)
    y += 58

    y = draw_table(d, y, rows)

    d.text((PAD, y), footer, font=FS, fill=DIM)
    ex_text = f"exit {exit_code}"
    ew = d.textlength(ex_text, font=FB)
    d.rounded_rectangle([W - PAD - ew - 20, y - 4, W - PAD, y + 20], radius=5, fill=badge_bg, outline=exit_col, width=1)
    d.text((W - PAD - ew - 10, y - 1), ex_text, font=FB, fill=exit_col)

    add(im, 3400)


# Scene 1: before-fix (exit 1 — Changes Requested; start on full result so frame 0 is rich)
render_scene(
    cmd_scenario="before-fix",
    badge_text="CHANGES REQUESTED",
    badge_fg=RED,
    badge_bg=(60, 20, 24),
    summary="5 required: 1 verified · 2 mismatch · 2 unverified",
    owner_label="Implementer",
    owner_text="CSV-001 rows=1000 expected `sync`, got `queue` (plus 1 mismatch, 2 unverified)",
    rows=[
        ("CSV-001 / decision_conform", "ran", "CI · gate", "MISMATCH", RED, "1 of 10 inputs failed (rows=1000)"),
        ("CSV-001 / unit", "—", "CI · tests", "MISMATCH", RED, "1 of 12 assertions failed"),
        ("RULER / ruler_diff", "—", "CI · gate", "UNVERIFIED", YELLOW, "skipped: outside git repo"),
        ("RULER / ruler_lock", "—", "CI · gate", "UNVERIFIED", YELLOW, "skipped: missing meta.lock"),
        ("CSV-001 / formal_proof", "—", "CI · gate", "VERIFIED", GREEN, "3 rows proved across 10 inputs"),
    ],
    footer="Counterexample: CSV-001 / decision_conform · rows=1000 expected `sync`, got `queue` (table `mode` row 2)",
    exit_code=1,
    exit_col=RED,
    include_prompt_first=False,
)

# Scene 2: after-fix (exit 3 — Hold)
render_scene(
    cmd_scenario="after-fix",
    badge_text="HOLD",
    badge_fg=YELLOW,
    badge_bg=(56, 42, 16),
    summary="5 required: 3 verified · 0 mismatch · 2 unverified",
    owner_label="CI Owner",
    owner_text="Run protected-file diff under git and verify against approved meta.lock",
    rows=[
        ("RULER / ruler_diff", "—", "CI · gate", "UNVERIFIED", YELLOW, "skipped: outside git repo"),
        ("RULER / ruler_lock", "—", "CI · gate", "UNVERIFIED", YELLOW, "skipped: missing meta.lock"),
        ("CSV-001 / formal_proof", "—", "CI · gate", "VERIFIED", GREEN, "3 rows proved across 10 inputs"),
        ("CSV-001 / decision_conform", "ran", "CI · gate", "VERIFIED", GREEN, "10/10 matched"),
        ("CSV-001 / unit", "not_run", "CI · tests", "VERIFIED", GREEN, "12 executed, 0 failed, 0 skipped"),
    ],
    footer="Skipped checks never vanish from the denominator — AI claims are shown, never trusted as proof.",
    exit_code=3,
    exit_col=YELLOW,
)

# Scene 3: all-pass (exit 0 — Ready for Review)
render_scene(
    cmd_scenario="all-pass",
    badge_text="READY FOR REVIEW",
    badge_fg=GREEN,
    badge_bg=(16, 48, 28),
    summary="5 required: 5 verified · 0 mismatch · 0 unverified",
    owner_label="Reviewer",
    owner_text="Review out-of-scope items and change intent — humans still own merge & release",
    rows=[
        ("CSV-001 / formal_proof", "—", "CI · gate", "VERIFIED", GREEN, "3 rows proved across 10 inputs"),
        ("CSV-001 / decision_conform", "ran", "CI · gate", "VERIFIED", GREEN, "10/10 matched"),
        ("RULER / ruler_diff", "—", "CI · gate", "VERIFIED", GREEN, "no protected-file changes"),
        ("RULER / ruler_lock", "—", "CI · gate", "VERIFIED", GREEN, "2 pinned files match meta.lock"),
        ("CSV-001 / unit", "not_run", "CI · tests", "VERIFIED", GREEN, "12 executed, 0 failed, 0 skipped"),
    ],
    footer="Exact SHA, run attempt, and policy revision verified · deterministic Markdown & JSON v1 output",
    exit_code=0,
    exit_col=GREEN,
)

os.makedirs(os.path.dirname(os.path.abspath(args.out)), exist_ok=True)
frames[0].save(
    args.out,
    save_all=True,
    append_images=frames[1:],
    duration=durations,
    loop=0,
    optimize=True,
)
print(f"Wrote {args.out} ({os.path.getsize(args.out):,} bytes, {len(frames)} frames)")
