---
name: Audio Mirror
description: A tray panel that mirrors one audio source to several outputs, each output drawn as a tile that is its own volume control.
colors:
  ground: "#0F0F11"
  card: "#1A1A1D"
  raised: "#242428"
  line: "rgba(255, 255, 255, 0.07)"
  ink: "#F5F5F7"
  ink-secondary: "#9A9AA2"
  accent: "#0A84FF"
  accent-text: "#4DA3FF"
  accent-fill: "rgba(10, 132, 255, 0.26)"
  idle-fill: "rgba(255, 255, 255, 0.05)"
  control: "rgba(255, 255, 255, 0.08)"
  danger: "#FF6961"
  menu: "#232327"
  ground-light: "#F2F2F4"
  card-light: "#FFFFFF"
  raised-light: "#EEEEF1"
  line-light: "rgba(0, 0, 0, 0.08)"
  ink-light: "#1C1C1E"
  ink-secondary-light: "#6B6B72"
  accent-light: "#007AFF"
  accent-text-light: "#0062CC"
  accent-fill-light: "rgba(0, 122, 255, 0.14)"
  idle-fill-light: "rgba(0, 0, 0, 0.035)"
  control-light: "rgba(0, 0, 0, 0.06)"
  danger-light: "#D70015"
  menu-light: "#FFFFFF"
typography:
  family: "Inter (bundled InterVariable.ttf), on every system"
  caption:
    fontSize: "12px"
    lineHeight: "16px"
    fontWeight: 400
  body:
    fontSize: "13px"
    lineHeight: "18px"
    fontWeight: 400
  body-strong:
    fontSize: "13px"
    lineHeight: "18px"
    fontWeight: 500
  title:
    fontSize: "15px"
    lineHeight: "20px"
    fontWeight: 600
  value:
    fontSize: "28px"
    lineHeight: "32px"
    fontWeight: 500
    letterSpacing: "-0.03em"
    opticalSize: 32
rounded:
  window: "14px"
  card: "18px"
  inner: "10px"
  menu: "12px"
  menu-item: "7px"
  capsule: "999px"
spacing:
  padding: "14px"
  gap: "8px"
  header-height: "56px"
  tile-height: "164px"
components:
  source-card:
    backgroundColor: "{colors.card}"
    rounded: "{rounded.card}"
    padding: "{spacing.padding}"
  tile:
    backgroundColor: "{colors.card}"
    rounded: "{rounded.card}"
    height: "{spacing.tile-height}"
  tile-fill-playing:
    backgroundColor: "{colors.accent-fill}"
  tile-fill-idle:
    backgroundColor: "{colors.idle-fill}"
  round-button:
    backgroundColor: "{colors.control}"
    size: "32px"
    rounded: "{rounded.capsule}"
  round-button-active:
    backgroundColor: "{colors.ink}"
    textColor: "{colors.ground}"
  menu:
    backgroundColor: "{colors.menu}"
    rounded: "{rounded.menu}"
    padding: "5px"
  switch:
    backgroundColor: "{colors.accent}"
    width: "32px"
    height: "20px"
---

# Design System: Audio Mirror

## Overview

**North Star: "One tile per output"**

People open the panel for a second, next to OBS or a game, to check that the sound flows, change a volume or mute an output. So the outputs are the panel: each one is a tile, and the tile is its volume control. Everything that is set once (the source) is a compact card, and everything that is rare (start with system, restart audio, version, quit) lives in the ⋯ menu.

The panel is 380 px wide and as tall as its content (494 px with three outputs and the Add tile). It has no footer and does not scroll until a fifth tile is added; from then on the body scrolls under the header, with half a row showing below the second one to say so.

## Layout

From top to bottom:

1. **Header, 56 px.** Logo (28 px), the name, the run state as text ("Mirroring to 2 of 3 outputs", after three small level bars that move with the sound and rest as a little equalizer, never as dots that would read as "…"), and the ⋯ button.
2. **Source card.** "Mirroring from", the source name, a chevron. Below it, the source level as a read-only meter and its value in dB. The whole top row is one button that opens the source menu.
3. **Tile grid.** Two columns, 8 px gap. One tile per output, in the order the user added them, then an Add output tile.

Outer padding 14 px. One gap value everywhere: 8 px.

## The output tile

- **Volume is the tile.** The tile fills from the bottom to the volume. Dragging up or down anywhere on the tile moves it from where it was (a full tile height is the full range); a click that does not move leaves it alone. The arrow keys step it by 5 % when the tile has focus, Home and End go to the ends, M mutes. The fill is accent-tinted while playing and neutral otherwise.
- **The value is the headline:** the volume in dB, 28 px, tabular figures. White when playing, secondary otherwise.
- **The name is split in two lines that never wrap.** Device names come from the system as "Name (Adapter)": the name goes on the first line, the adapter on the second, in secondary color. Each line is cut with an ellipsis. A renamed output shows the new name and keeps the adapter. The system default says so on the second line ("Realtek Audio, default", or "Default device" without an adapter). A refused rename shows "Name refused" there, in danger.
- **Device glyph:** headphones, cable (virtual cables) or display (HDMI, DisplayPort), guessed from the name; a speaker otherwise.
- **Top row:** device glyph, state as text, mute button. States: "Playing" (accent, with level bars), "Muted" (secondary), "Unavailable" (danger, the second line becomes "Reconnecting").
- **Mute:** a 32 px round button. Muted, it turns solid ink with a crossed speaker.
- **Right-click** (or the menu key) opens: Mute (M), Rename, a separator, Remove from outputs (danger). This replaces the old Edit mode.
- **Outline:** a 1 px line drawn above the fill, so the edge stays continuous at any volume.

## Add output

A tile with a plus and "N available" ("Searching…" while the devices load, "None available"). It opens a popover anchored above it (below it when there is more room there), listing the devices that can be added, each with an Add button. The device used as the source is listed but disabled, with its reason written out: "Used as the source, it would echo".

## Menus and popovers

Everything that opens is a popover anchored to what was clicked: the source menu under the source card, Add output above its tile, the ⋯ menu under its button, the context menu at the pointer. No bottom sheets and no dimmed backdrop. Escape or a click elsewhere closes them. Items are 32 px tall (46 px when they carry a second line), with full keyboard control.

The ⋯ menu holds, in order: Start with system (switch), Restart audio, then the version with "Up to date" (or "Restart to update" when an update is installed, and the item then restarts), then Quit Audio Mirror. While an update waits, a small accent dot sits on the ⋯ button. Toggling the switch keeps the menu open.

The source menu opens on the current source, with a check beside it and its groups headed (Output devices, Input devices). The other menus open with nothing highlighted; the arrows, Home and End move the highlight, Return or Space choose, Escape or Tab close. A menu never leaves the window: it is cut to the room there is and scrolls.

## Colors

Dark by default, light when the system is light; the light values sit beside the dark ones in the front matter. One accent, Apple system blue, used for what plays and what can be acted on. At run time the accent follows the system accent color where the platform exposes it, with this blue as the default. One red for errors and Remove. No gradient anywhere in the interface; the only one is inside the app icon.

## Typography

Inter on every system, from the bundled `InterVariable.ttf` (SF Pro is no longer used on macOS, so the panel looks the same everywhere). Four sizes only: 12, 13, 15 and 28. Weights 400, 500, 600. The 28 px values use Inter's display optical size and tabular figures, so dB values do not shift as they change. Slint can set neither a variable font's optical size nor an OpenType feature, so both are baked into a 4 KB font of their own, `InterDisplayFigures.ttf` (Inter at opsz 32 and weight 500, tabular digits in place of the default ones, only the characters of a value), built by `scripts/build-figures-font.py`; the unit follows at 13 px in secondary. Text lines have the heights of the scale (16 px for 12 px text, 18 px for 13 px), set where a layout depends on them.

## Shapes and depth

Window 14 px (8 px on Windows 11, which rounds the window itself and draws its shadow), cards and tiles 18 px, inner squares 10 px, menus 12 px, menu items 7 px, everything round that you press. Cards are flat with a 1 px line; only menus cast a shadow. The window has a 1 px rim.

The window is opaque: no Acrylic, vibrancy or Liquid Glass under it. The panel lives next to games, and a blur nobody sees still costs the GPU.

## Icons

One set, Lucide (ISC license), one stroke width (1.75) at 18 px, 16 px inside round buttons. Every state still has its text beside its glyph.

## Logo

A disc cut by a water line: the top half solid, the bottom half its reflection at 32 % opacity, on a graphite square. The wordmark is "Audio **Mirror**": Inter, "Audio" regular and "Mirror" semibold, letter spacing -0.035em. Source file: `app/icons/logo.svg`. The macOS menu bar uses `tray-template.png`, the same disc in black with alpha.

## Motion

Snappy before anything else: short, on a sharp ease-out (Slint's `ease-out-quart`), never a bounce. A motion that is still finishing after the hand has moved on reads as lag. Slint's `spring()` keeps a long tail, so it is not used.

- **Durations:** 140 ms for what opens or turns, 280 ms on a softer cubic ease-out for what travels (a volume step, tiles taking new places), 150 ms for a tile going away, 120 ms for colors and fades, 80 ms for what closes, 60 ms for a press going down.
- **Menus:** the highlight follows the pointer at once, set in Slint on hover (never through a Rust round trip) and never faded. Over a line that cannot be chosen (the version when it is up to date, the captured device), or out of the menu, nothing stays lit.
- **Popovers** grow from their anchor (scale 0.96 to 1 with a fade) and fade back out quicker than they came.
- **Tiles:** nothing staggers or settles as the panel opens. A new tile fades in where it lands while the Add tile glides to its next place, the window growing first. A removed tile fades and gives a little (94 %), then the others glide into its place, and the window shrinks only once they are there (`hold-height`), so nothing is cut off on the way and only one thing moves at a time.
- **The fill** follows a drag with no easing at all, a step from the keys glides in 280 ms.
- **Presses** give a little (round buttons to 92 %, the Add tile to 97 %) and come back in 140 ms.
- **Small things:** the switch knob crosses, the source chevron turns over and the Add plus turns into a cross, all in 140 ms.
- **The level bars** move with the real signal.

With reduced motion on in the system, every duration is zero.

## In the code

- Every token lives in the `Theme` global of `app/src/ui/panel.slint`, with the front matter's values; what the system gives (radius, accent, reduced motion) in `Platform`. Two states the front matter does not list: `control-pressed` (a pressed control) and `menu-shadow`. A new color goes there first, never inline.
- Every duration comes from `Theme` (`move`, `glide`, `leave`, `fade`, `exit`, `press`). `panel.rs` mirrors `glide` and `leave` as `GLIDE` and `LEAVE`: change them together, so reduced motion stops all of it.
- The look is checked by `cargo test --manifest-path app/Cargo.toml preview -- --ignored`, which renders the panel, each popover, a rename and the splash to `app/target/preview-*.png` and drives the tiles with the pointer and the keys. It also asserts the 494 px height, and draws the README's pictures in both themes to `docs/images`: run it after any visual change so they never show an old design.
- Tiles are keyed by device id (`sync_keyed` in `panel.rs`): adding or removing an output never redraws the others.

## Do's and Don'ts

- **Do** write every state as text, even beside a glyph.
- **Do** keep one accent and four type sizes.
- **Do** anchor everything that opens to what was clicked.
- **Don't** add hover effects to anything that is not clickable.
- **Don't** let a device name wrap.
- **Don't** write an em dash in UI copy.
- **Don't** put a material or a blur under the window.
- **Don't** animate with a duration that is not one of `Theme`'s.
