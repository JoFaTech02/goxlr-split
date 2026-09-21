#!/usr/bin/env python3
"""WCAG 2 contrast check for GoXLR Split's colour tokens, read from src/index.css.

    python3 scripts/contrast.py

Text needs 4.5:1 (AA). Parts of controls that must be seen, like a switch track, need 3:1.
Panels are see-through, so each is composited over the ground it really sits on, and the
light theme is checked over its most saturated backdrop pool as well as over plain grey.
"""
import re, sys, pathlib

css = (pathlib.Path(__file__).parent.parent / "src/index.css").read_text()

def block(selector_regex):
    m = re.search(selector_regex + r"\s*\{(.*?)\n\}", css, re.S)
    return dict(re.findall(r"--([\w-]+):\s*([^;]+);", m.group(1))) if m else {}

light = {**block(r"@theme"), **block(r":root")}
dark = {**light, **block(r'\[data-theme="dark"\]')}

def rgba(value):
    value = value.strip()
    if value.startswith("#"):
        h = value[1:]
        return tuple(int(h[i:i + 2], 16) for i in (0, 2, 4)) + (1.0,)
    nums = [float(n) for n in re.findall(r"[\d.]+", value)]
    return (nums[0], nums[1], nums[2], nums[3] if len(nums) > 3 else 1.0)

def over(top, ground):
    r, g, b, a = top
    return tuple(a * c + (1 - a) * gc for c, gc in zip((r, g, b), ground[:3])) + (1.0,)

def luminance(c):
    def lin(v):
        v /= 255
        return v / 12.92 if v <= 0.03928 else ((v + 0.055) / 1.055) ** 2.4
    return 0.2126 * lin(c[0]) + 0.7152 * lin(c[1]) + 0.0722 * lin(c[2])

def ratio(a, b):
    la, lb = sorted((luminance(a), luminance(b)), reverse=True)
    return (la + 0.05) / (lb + 0.05)

failures = 0
def check(theme, name, fg, bg, need):
    global failures
    r = ratio(fg, bg)
    ok = r >= need
    failures += not ok
    print(f"  {'ok  ' if ok else 'FAIL'} {r:5.2f}:1  (needs {need})  {name}")

for title, t, grounds in (("LIGHT", light, {"grey": None, "pastel pool": "backdrop-a"}), ("DARK", dark, {"ground": None})):
    print(title)
    canvas = rgba(t["color-canvas"])
    for ground_name, pool in grounds.items():
        ground = over(rgba(t[pool]), canvas) if pool else canvas
        panel = over(rgba(t["color-surface"]), ground)      # a strip or card
        chip = over(rgba(t["color-solid"]), panel)           # an app chip, the pill, a dialog
        well = over(rgba(t["color-raised"]), chip)           # a hovered row, the view switch
        print(f" over {ground_name}:")
        for ink in ("ink", "ink-muted", "ink-faint"):
            check(title, f"{ink} on a panel", rgba(t[f"color-{ink}"]), panel, 4.5)
            check(title, f"{ink} on a chip or dialog", rgba(t[f"color-{ink}"]), chip, 4.5)
        check(title, "ink-muted on a hovered row", rgba(t["color-ink-muted"]), well, 4.5)
        check(title, "ink-faint on the ground (footer hint)", rgba(t["color-ink-faint"]), ground, 4.5)
        check(title, "warning text on a panel", rgba(t["color-warning"]), panel, 4.5)
        check(title, "accent text on a chip (Yes, links)", rgba(t["color-accent"]), chip, 4.5)
        check(title, "text on the accent (main button)", rgba(t["color-on-accent"]), rgba(t["color-accent"]), 4.5)
        check(title, "text on danger (confirm remove)", rgba(t["color-on-danger"]), rgba(t["color-danger"]), 4.5)
        check(title, "switch, on, against its row", rgba(t["color-success"]), chip, 3.0)
        check(title, "level bar against its track", rgba(t["color-accent"]), over(rgba(t["color-raised"]), panel), 3.0)

print(f"\n{failures} failing" if failures else "\nall pass")
sys.exit(1 if failures else 0)
