#!/usr/bin/env python3
"""Render site/og-image.png (EN) and site/og-image-ja.png (JA) for social cards & SEO."""
import os
from PIL import Image, ImageDraw, ImageFont

W, H = 1200, 630
BG = (11, 17, 27)
CARD = (20, 29, 43)
BORDER = (45, 62, 86)
FG = (241, 245, 249)
MUTED = (148, 163, 184)
GREEN = (52, 211, 153)
YELLOW = (251, 191, 36)
RED = (248, 113, 113)
BLUE = (56, 189, 248)

SF_BOLD = "/Library/Fonts/SF-Compact-Display-Bold.otf"
SF_REG = "/Library/Fonts/SF-Compact-Display-Regular.otf"
MENLO = "/System/Library/Fonts/Menlo.ttc"
HIRA_W6 = "/System/Library/Fonts/ヒラギノ角ゴシック W6.ttc"
HIRA_W3 = "/System/Library/Fonts/ヒラギノ角ゴシック W3.ttc"

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))


def draw_icon(d, x, y, size=68):
    d.rounded_rectangle([x, y, x + size, y + size], radius=16, fill=(15, 23, 42), outline=GREEN, width=2)
    rows = [(GREEN, 0.28), (YELLOW, 0.50), (RED, 0.72)]
    for col, frac in rows:
        cy = y + int(size * frac)
        cx = x + int(size * 0.28)
        r = 6
        d.ellipse([cx - r, cy - r, cx + r, cy + r], fill=col)
        d.rounded_rectangle([x + int(size * 0.44), cy - 4, x + int(size * 0.80), cy + 4], radius=3, fill=(203, 213, 225))


def draw_pill(d, x, y, text, color, fill, font):
    tw = d.textlength(text, font=font)
    d.rounded_rectangle([x, y, x + tw + 26, y + 36], radius=18, fill=fill, outline=color, width=1)
    d.text((x + 13, y + 7), text, font=font, fill=color)
    return x + tw + 38


def render_og(out_path, title_line1, title_line2, subtitle, pills, rows, footer_right, is_ja=False):
    im = Image.new("RGB", (W, H), BG)
    d = ImageDraw.Draw(im)

    # Subtle grid / glow accents
    d.rectangle([0, 0, W, 6], fill=GREEN)
    d.rounded_rectangle([42, 42, W - 42, H - 42], radius=22, fill=(15, 23, 36), outline=BORDER, width=2)

    f_brand = ImageFont.truetype(MENLO, 26, index=1)
    f_title = ImageFont.truetype(HIRA_W6 if is_ja else SF_BOLD, 42 if is_ja else 50)
    f_sub = ImageFont.truetype(HIRA_W3 if is_ja else SF_REG, 22 if is_ja else 24)
    f_pill = ImageFont.truetype(HIRA_W6 if is_ja else MENLO, 15 if is_ja else 16, index=0 if is_ja else 1)
    f_row = ImageFont.truetype(HIRA_W3 if is_ja else MENLO, 17)
    f_row_b = ImageFont.truetype(HIRA_W6 if is_ja else MENLO, 17, index=0 if is_ja else 1)

    draw_icon(d, 80, 78, 60)
    d.text((158, 92), "pr-verification-report", font=f_brand, fill=FG)

    d.text((80, 168), title_line1, font=f_title, fill=FG)
    d.text((80, 226), title_line2, font=f_title, fill=GREEN)
    d.text((80, 298), subtitle, font=f_sub, fill=MUTED)

    px = 80
    for text, col, fill in pills:
        px = draw_pill(d, px, 354, text, col, fill, f_pill)

    # Right-bottom / bottom preview card
    d.rounded_rectangle([80, 418, W - 80, 548], radius=14, fill=CARD, outline=BORDER, width=1)
    ry = 436
    for badge, bcol, text in rows:
        d.rounded_rectangle([100, ry, 250, ry + 28], radius=6, fill=(13, 19, 30), outline=bcol, width=1)
        bw = d.textlength(badge, font=f_row_b)
        d.text((175 - bw / 2, ry + 4), badge, font=f_row_b, fill=bcol)
        d.text((272, ry + 4), text, font=f_row, fill=FG)
        ry += 35

    f_foot = ImageFont.truetype(MENLO, 16, index=0)
    d.text((80, 560), "github.com/karamage/pr-verification-report", font=f_foot, fill=MUTED)
    fw = d.textlength(footer_right, font=f_foot)
    d.text((W - 80 - fw, 560), footer_right, font=f_foot, fill=BLUE)

    os.makedirs(os.path.dirname(out_path), exist_ok=True)
    im.save(out_path, optimize=True)
    print(f"Wrote {out_path} ({os.path.getsize(out_path):,} bytes)")


render_og(
    out_path=os.path.join(ROOT, "site", "og-image.png"),
    title_line1="Verify what CI actually checked.",
    title_line2="Never lose a skipped check.",
    subtitle="Reconcile an approved check policy against CI & rubicon records in 2 lines per PR.",
    pills=[
        ("Rust CLI", BLUE, (15, 38, 60)),
        ("Zero LLM / Offline", GREEN, (12, 46, 36)),
        ("Deterministic JSON & MD", YELLOW, (54, 40, 14)),
    ],
    rows=[
        ("EXIT 1", RED, "Changes Requested — counterexample-backed mismatch (rows=1000: sync vs queue)"),
        ("EXIT 3", YELLOW, "Hold — required check missing, skipped, stale SHA, or timed out"),
        ("EXIT 0", GREEN, "Ready for Review — every required check verified for this exact SHA & run"),
    ],
    footer_right="MIT / Apache-2.0 · Rust 1.74+",
    is_ja=False,
)

render_og(
    out_path=os.path.join(ROOT, "site", "og-image-ja.png"),
    title_line1="CIが本当に確かめた範囲を、",
    title_line2="PRの先頭2行で読む。",
    subtitle="承認済みの検査一覧と実行記録を1件ずつ突き合わせ、未着・省略・旧SHAを見逃さないCLI。",
    pills=[
        ("Rust CLI", BLUE, (15, 38, 60)),
        ("AI不使用・オフライン", GREEN, (12, 46, 36)),
        ("GitHub Actions", YELLOW, (54, 40, 14)),
    ],
    rows=[
        ("終了 1", RED, "差し戻し — 入力・期待値・実測が揃う反例・不一致を検出"),
        ("終了 3", YELLOW, "保留 — 必須検査の結果未着・省略・時間切れ・旧SHAを区別"),
        ("終了 0", GREEN, "人のレビューへ — 対象コミットと実行IDで必須検査をすべて確認済み"),
    ],
    footer_right="MIT / Apache-2.0 · Rust 1.74+",
    is_ja=True,
)
