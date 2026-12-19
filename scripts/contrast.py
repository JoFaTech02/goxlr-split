#!/usr/bin/env python3
"""WCAG 2 contrast check for GoXLR Split's colour tokens, read from src/index.css.

    python3 scripts/contrast.py

Text needs 4.5:1 (AA). Shapes that must be seen need 3:1: a switch, a level against its
track, a filled done or error mark. A card's edge is drawn in its own colour, so it is
checked against the ground at 1.9:1, the most a quiet outline can carry without shouting.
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

for title, t in (("LIGHT", light), ("DARK", dark)):
    print(title)
    c = lambda name: rgba(t[f"color-{name}"])
    ground, card, bar, chip = c("canvas"), c("surface"), c("bar"), c("raised-soft")
    for ink in ("ink", "ink-muted", "ink-faint"):
        check(title, f"{ink} on a card", c(ink), card, 4.5)
        check(title, f"{ink} on an app chip", c(ink), chip, 4.5)
        check(title, f"{ink} on the ground", c(ink), ground, 4.5)
    check(title, "ink-muted on the top bar", c("ink-muted"), bar, 4.5)
    check(title, "ink-muted on a hovered row", c("ink-muted"), c("raised"), 4.5)
    check(title, "selected view text", c("on-view"), c("view-on"), 4.5)
    check(title, "main button text on ink", c("on-ink"), c("ink"), 4.5)
    check(title, "green done text on a card", c("success-ink"), card, 4.5)
    check(title, "green done text on the ground", c("success-ink"), ground, 4.5)
    check(title, "warning text on a card", c("warning"), card, 4.5)
    check(title, "accent text on a chip (Yes, links)", c("accent"), chip, 4.5)
    check(title, "text on danger (confirm remove)", c("on-danger"), c("danger"), 4.5)
    tint = lambda name, a: over(c(name)[:3] + (a,), card)
    check(title, "Remove text on its red hover", c("danger"), tint("danger", 0.08), 4.5)
    check(title, "Run setup again text on its blue hover", c("accent"), tint("accent", 0.08), 4.5)
    check(title, "card edge against the ground", c("edge"), ground, 1.9)
    check(title, "dialog row edge against the dialog", c("edge"), c("solid"), 1.6)
    check(title, "dialog row fill against the dialog", c("choice"), c("solid"), 1.1)
    check(title, "dialog row hover against the row", c("choice-hover"), c("choice"), 1.1)
    for ink in ("ink", "ink-muted"):
        check(title, f"{ink} on a dialog row", c(ink), c("choice"), 4.5)
        check(title, f"{ink} on a hovered dialog row", c(ink), c("choice-hover"), 4.5)
    check(title, "selected view against its track", c("view-on"), c("raised"), 1.2)
    check(title, "switch off against its card", c("switch-off"), card, 3.0)
    check(title, "switch on against its card", c("success"), card, 3.0)
    check(title, "done mark against its card", c("success"), card, 3.0)
    check(title, "check inside the done mark", c("on-success"), c("success"), 3.0)
    check(title, "error mark against its card", c("danger"), card, 3.0)
    check(title, "level bar against its track", c("accent"), c("track"), 3.0)
    check(title, "fader bar against its track", c("switch-off"), c("track"), 1.5)
    check(title, "dashed drop outline on a card", c("switch-off"), card, 3.0)

print(f"\n{failures} failing" if failures else "\nall pass")
sys.exit(1 if failures else 0)
