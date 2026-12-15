# assets/

Branding sources and demo media for tracers.

## Layout

```text
assets/
├── branding/
│   ├── svg/    # canonical SVG sources (logo, favicon, square, og)
│   └── png/    # rendered PNGs — generated, do not edit by hand
├── svg/, png/, images/   # legacy top-level copies — do not add new files
├── demo/
│   ├── svg/    # animated terminal demo (SMIL) + static terminal.svg frame
│   ├── png/    # rendered frames — generated
│   └── gif/    # demo.gif — generated
├── screenshots/   # CLI + graph explorer PNGs — generated
├── screenshot.py   # playwright capture script (viewer states + terminal shots)
├── screenshots.sh  # builds tracers-cli, then runs screenshot.py
├── svg-to-png.sh    # every */svg/*.svg -> sibling */png/*.png (rsvg-convert)
└── sync-assets.sh   # branding SVGs -> packages/landing/public (+ og.png, favicon.ico)
```

## Brand mark

The logo/favicon glyph is the tracers mark. When the mark changes, source the
glyph from a **`react-icons/pi` (Phosphor) icon SVG** — the same icon set the
landing page uses — not a hand-drawn path. Keep the brand's background colour
and stroke styling; regenerate PNGs afterwards.

## Regenerate

```bash
assets/svg-to-png.sh     # needs librsvg (brew install librsvg)
assets/sync-assets.sh    # needs rsvg-convert + ImageMagick for favicon.ico
assets/screenshots.sh    # needs Python playwright + chromium
```

`screenshots.sh` scans the tracers repository itself (~8k nodes) and captures
`assets/screenshots/`: `cli-*.png` terminal shots of the main commands
(including `report`, `diagnose`, `bench`, `--terse`) and `viewer-*.png` states
of the explorer and static exports (`graph.html` overview/community/search/
node views, plus the `callflow` and `tree` HTML formats). Set `TRACERS_BIN` to
screenshot a release/other binary; everything else is regenerated each run.

`sync-assets.sh` copies the branding SVGs into `packages/landing/public/`,
renders `og.png`, and builds `favicon.ico` (16/32/48/256) with `magick`.
