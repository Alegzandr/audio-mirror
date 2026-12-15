#!/usr/bin/env python3
"""Builds the font of the panel's 28 px dB values from the bundled Inter.

Slint cannot set a variable font's optical size or turn on an OpenType
feature, so what DESIGN.md asks of these values (Inter's display optical
size, tabular figures) is baked into a small font of its own: Inter pinned
at opsz 32 and weight 500, the tabular digits mapped in place of the
default ones, and only the characters a value uses. Inter is under the SIL
Open Font License, with no reserved name.

Usage: python3 -I scripts/build-figures-font.py  (needs fontTools)
"""

from pathlib import Path

from fontTools import subset
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer

ROOT = Path(__file__).resolve().parent.parent
SOURCE = ROOT / "app/assets/fonts/InterVariable.ttf"
TARGET = ROOT / "app/assets/fonts/InterDisplayFigures.ttf"
FAMILY = "Inter Display Figures"
DIGITS = "0123456789"
# Digits, the decimal marks, the minus and infinity of a value.
TEXT = DIGITS + ".,−∞ "

font = TTFont(SOURCE)
font = instancer.instantiateVariableFont(font, {"opsz": 32, "wght": 500})

NAMES = ["zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine"]
for table in font["cmap"].tables:
    if table.isUnicode():
        for d, name in zip(DIGITS, NAMES):
            table.cmap[ord(d)] = f"{name}.tf"

options = subset.Options()
options.layout_features = []
options.name_IDs = ["*"]
options.notdef_outline = True
subsetter = subset.Subsetter(options)
subsetter.populate(unicodes=[ord(c) for c in TEXT])
subsetter.subset(font)

names = font["name"]
for record in list(names.names):
    if record.nameID in (16, 17, 21, 22, 25):
        names.removeNames(nameID=record.nameID)
names.setName(FAMILY, 1, 3, 1, 0x409)
names.setName("Regular", 2, 3, 1, 0x409)
names.setName(f"{FAMILY} Regular", 4, 3, 1, 0x409)
names.setName(FAMILY.replace(" ", "") + "-Regular", 6, 3, 1, 0x409)
names.setName(f"{FAMILY}; derived from Inter", 3, 3, 1, 0x409)
font["OS/2"].usWeightClass = 400

font.save(TARGET)
print(f"{TARGET.relative_to(ROOT)}: {TARGET.stat().st_size} bytes")
