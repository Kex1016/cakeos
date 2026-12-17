# Logo

The Cake, a tarot card for an arcana that doesn't exist: a crescent moon and stars over a cake,
in a double pine frame. Drawn on a pixel grid in haiiro (Rosé Pine for dark backgrounds, Rosé
Pine Dawn for light ones). It stands beside hecate's triple moon.

- `cakeos.svg`: the card alone, transparent, follows `prefers-color-scheme`.
- `cakeos-icon-dark.svg`, `cakeos-icon-light.svg`: square icon on a filled tile, 32x32 grid.
- `cakeos-icon-16-dark.svg`, `cakeos-icon-16-light.svg`: its own 16x16 drawing, for favicons
  and anything under 32 px.
- `cakeos-lockup-dark.svg`, `cakeos-lockup-light.svg`: card and wordmark, transparent; "dark"
  is for dark backgrounds.

Every shape is whole pixels with `shape-rendering="crispEdges"`, so scale by whole multiples.
The wordmark is Jacquard 24 (OFL 1.1, github.com/google/fonts `ofl/jacquard24`), traced on the
font's own pixel grid.
