# Rapport design system: Nocturne

Nocturne is Rapport's chosen look: dark, focused and map-first, like a star
chart of your workplace. The visual reference (logo, colours, type and mock
screens) is the slide deck in [`docs/design/nocturne.html`](design/nocturne.html);
open it in a browser and use ← →. This file is the rulebook that keeps the code
consistent with it. Tokens live in `src/styles/tokens.css`; never hard-code a
colour in a component.

## Ideas

- **Focused.** A dark plum ground lets faces and connections glow. Dark is the
  default theme; light ("Nocturne by day") is the same idea in daylight.
- **Spatial.** The Landscape (graph) is the home screen and the first item in
  the rail. Everything else is reachable from it.
- **Precise.** Space Grotesk headings, Inter text, a narrow icon rail, thin
  luminous lines for relationships.
- **You are gold.** Gold (`--warm`) only ever means *you* ("me"). Pink
  (`--accent`) is for action, selection and focus.

## Logo

A constellation of people that draws an R. The gold star is you, the pink star
is the person you are trying to reach.

- `design/logo.svg`: the mark on its plum tile (used in the app).
- `design/icon.svg` → `design/icon-1024.png`: the macOS-grid app icon
  (824 px squircle, 100 px margin, soft glow). Regenerate the app icons with
  `npx tauri icon design/icon-1024.png` (then delete `icons/android` and `icons/ios`).

## Colour

| Token | Dark | Light | Use |
|---|---|---|---|
| `--bg` | `#130F1C` | `#F7F5FB` | Ground |
| `--rail` | `#0E0B15` | `#EFEBF6` | Icon rail |
| `--surface` / `-2` / `-3` | `#1D1729` / `#261F35` / `#30283F` | white / `#F2EFF8` / `#E8E3F1` | Cards, hovers, pressed |
| `--border` / `-strong` | `#332A45` / `#463B5C` | `#E3DDEE` / `#CDC4DC` | Lines, input borders |
| `--text` / `-muted` / `-faint` | `#F1ECFA` / `#A99FBF` / `#6F6585` | `#1D1729` / `#675E7C` / `#978EAD` | Text |
| `--accent` | `#FF7AB6` (text on it `#1A0E17`) | `#D6337F` | Buttons, selection, focus |
| `--warm` | `#FFC46B` | `#D98A0B` | You |

Accent choices in Settings: Pink (default), Teal, Lavender, Sky, Mint.

**Entities** (graph nodes, chips, icons): person `#B9A6FF` circle, team
`#4FD1C5` and department `#5FB4E8` rounded rectangles, company `#8E86A8`,
project `#FFC46B` diamond (or a dashed outline around its teams when they all sit in one unit), topic `#FF7AB6` (chips and icons only; skills are not drawn on the Landscape).

**Scale** (sentiment −2…+2 and skill level, one ramp): hostile `#FF5D6C`,
cool `#FF9F5A`, acquainted / neutral `#7D7394`, friendly `#7FD8A6`, close `#3DDC97`.
Negative relationship edges are always dashed so colour is never the only signal.

## Type

Inter Variable for text, Space Grotesk Variable for headings (h1, h2, names,
ranks), both bundled through `@fontsource-variable/*` (no network). Body 14px,
small 13, labels 12, page titles 22, profile name 30. Sentence case everywhere.

## Space and shape

4px grid (`--sp-1`…`--sp-12`). Radius 6 (inputs, buttons), 10 (cards, rail
items), 14 (dialogs). Control height 36 (30 in compact density). Shadows are
deep and soft in dark; elevated floating panels use `--glass` with a blur.

## Layout

- **Rail** (64px): logo, search (⌘K), Landscape, People, Who to ask,
  Organization; Settings and Lock at the bottom. Tooltips on hover. The active
  item has a soft pink tile and a glowing bar on the left edge.
- **Pages**: 68px header (title + subtitle), content padded 32px.
- **Landscape**: full-bleed graph on a dotted ground with a soft pink glow.
  Floating glass panels: toolbar (find, view switch, view options, Reset
  layout), inspector on the right, legend bottom-left, zoom bottom-right.
  Panning never moves a node: middle-drag, Space-drag and trackpad two-finger
  scroll pan (src/mapPan.ts); left-drag on a node still moves it.
  Two views, Structure first:
  - **Structure**: companies, departments and teams are nested boxes (tinted in
    their kind's colour, or a custom one) with their people inside, in a fixed
    layout like an org chart: sibling units sit side by side (companies in a
    row, a company's departments in one row, a department's teams in one row),
    and only the companies wrap into more rows to keep the map about screen
    shaped (src/landscapeLayout.ts). No lines: a project is a dashed outline around its teams when
    they share one parent, else a diamond that lights its teams on hover.
    Externals appear a second time as a dashed, faded "ghost" in the team they
    work in. A Projects chip hides the outlines.
    **Highlight who knows…** dims everyone except the people Who to ask finds
    for a chosen skill, project or unit; they get a green ring and their level
    or role as caption, and a ranked list sits on the right. Who to ask has
    "Show on map", which opens Structure with that highlight. (This was the
    separate Lens view until v0.12.0.)
  - **Network**: people only, force layout. Relationship edges (one per pair,
    no arrows) are curved and glow in their sentiment colour; former
    colleagues (shared a team that one of them left) are a faint dotted line.
    Each person's ring is their home team's colour, and teammates are pulled
    together. Options: All / Friendly / Tensions, a Team filter (the team plus
    the people they know), and Centre on me: concentric rings by steps away, drawn as dashed circles
    labelled Know directly / One intro away / Two or more intros / No friendly
    path (an SVG layer behind the graph that follows pan and zoom).
  Skills are never drawn on the map. You have a gold ring in every view.

## Components

Defined in `src/components/ui.tsx` and `src/styles/components.css`: Button
(primary / secondary / ghost / danger), IconButton, Field, Switch, Segmented,
Card, Avatar (photo or initials on one of 8 muted hues; gold ring for you),
Chip, ScalePill, LevelMeter, EntityIcon, Tabs, Menu, Dialog (replaces every
`confirm`/`prompt`), Toast, CommandPalette.

## Rules

- Photos are stored inside the vault only, cropped square and resized to
  512px (+96px thumbnail) JPEG in the UI before saving.
- Nothing may load from the network: fonts, icons and the graph library are bundled.
- Tauri freezes `Object.prototype`; check new libraries with `npm run mock`
  plus `Object.freeze(Object.prototype)` (this is why the graph uses
  Cytoscape's built-in CoSE layout instead of fCoSE).
- `npm run mock` runs the UI in a browser with fake sample data (`dev/mock`)
  for design work and screenshots.
