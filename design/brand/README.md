# Xyn.OS logo files

Everything in this folder except `src/` is written by `design/tools/build_brand.py`. Do not edit the SVG files by hand; change the script or the source paths and run it again. The files hold only paths and straight gradients, and the script refuses to write anything else. The reasoning is in [docs/design/07-brand.md](../../docs/design/07-brand.md).

| File | Use it for |
|---|---|
| `xyn-os-on-dark.svg` | **The logo on the interface**, the boot screen and any dark ground. Light ramp, amber dot |
| `xyn-os.svg` | The logo on white or paper. The grey-to-black shading of the original artwork, amber dot |
| `xyn-os-white.svg`, `xyn-os-black.svg` | One flat colour, dot included. Engraving, stencils, one-colour print, text-mode fallbacks |
| `xyn-os-long-tail.svg`, `xyn-os-long-tail-on-dark.svg` | Alternate: the same logo with the tail of the X at the length it was drawn for "Xynprize". The founder chose the shortened tail on 2026-11-29, so these are not the logo |
| `xyn-mark.svg`, `xyn-mark-on-dark.svg` | The X-y stroke alone, for places where the name is already written next to it |
| `xyn-icon.svg` | Square icon: the crossing of the X on a dark tile with the amber dot. Launcher button, task switcher, file icon. Three paths, with no clip path and no `rect`, so every SVG reader draws the same thing |
| `xyn-os-construction.svg` | The lettering with its guide lines. Documentation only |
| `src/xyn-os.paths.json` | The X-y stroke and the n, traced from the founder's source artwork, with the measured shading. Input to the build script |

## Whose it is

The X-y stroke and the n are the founder's own artwork, taken from his XynPrize logo. The layered source file stays with him and is **not** in this repository; `src/xyn-os.paths.json` holds only the two traced outlines and the measured shading.

[ADR 018](../../docs/adr/018-license.md) licenses the code, Nix modules, scripts and docs in this repository. It does not mention logos. **Whether these logo files carry that licence or are reserved as the project's mark has not been decided.** Until the founder decides, do not reuse the logo for another product.

## Rules

- Keep clear space the height of the n on every side.
- Do not stretch, slant, outline or recolour it. The dot is the only part that takes colour, and its colour is `color.accent.base`.
- No glow or shadow on the still logo. Movement and light belong to the boot animation.
- Below 160 px wide, use `xyn-icon.svg` or `xyn-mark*.svg` instead of the full logo.

## Rebuild

```sh
python3 design/tools/build_brand.py          # writes the SVG files
python3 design/tools/build_brand.py --check  # fails if a committed file is stale
node design/preview/shot.js brand            # redraws design/preview/brand.png
```

Retracing is needed only if the source artwork changes. It needs the founder's file and a few Python packages named at the top of the script:

```sh
python3 design/tools/trace_brand_source.py /path/to/xnyprize_logo_designs.psd
```
