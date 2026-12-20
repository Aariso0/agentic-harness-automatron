# 0036: The Flatpak exports the rendered PNG icon

- Status: accepted
- Date: 2026-12-10

## Context

After the Flatpak began building and launching the AppDir (see
[D35](0035-the-flatpak-runs-the-copied-appdir-apprun.md)), `flatpak build-export`
still failed:

```
.../share/icons/hicolor/scalable/apps/io.github.Aariso0.Automatron.svg is not a valid icon: Format not recognized
```

`flatpak build-export` validates every file below `share/icons/hicolor` with
`flatpak-validate-icon`. That validator reads formats through the host's
gdk-pixbuf, and the Ubuntu runner has no SVG loader. The SVG itself is valid on
hosts that have one.

## Decision

The Flatpak installs the 256x256 PNG that the AppDir stage already renders from
the SVG for `linuxdeploy`. The manifest installs
`io.github.Aariso0.Automatron.png` into
`share/icons/hicolor/256x256/apps/` and does not install the SVG below
`share/icons`.

The AppImage, archives, deb, and rpm keep the scalable SVG.

## Alternatives considered

- **Install the SVG loader on the runner.** Rejected: the export then depends on
  a host gdk-pixbuf loader, and the validator runs in a sandbox with its own
  view of the filesystem.
- **Ship both the SVG and the PNG in the Flatpak.** Rejected: every icon under
  `share/icons` is validated, so the SVG would still fail the export.
- **Render a larger PNG only for the Flatpak.** Rejected for now: the 256x256
  icon already exists in the AppDir, and one size is enough for the preview.

## Consequences

- The Flatpak exposes a single 256x256 PNG icon; HiDPI and symbolic variants are
  not shipped yet.
- Removing the AppDir icon step breaks the Flatpak build.
  `tests/release_automation.rs` asserts the PNG install, the missing SVG install,
  and the AppDir render.
