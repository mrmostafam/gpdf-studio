---
name: GPDF Studio
description: Offline Windows PDF workbench design system (native GPUI)
colors:
  canvas-dark: "#0b0c10"
  canvas-light: "#f3f5f9"
  sidebar-dark: "#12141c"
  sidebar-light: "#e8ebf2"
  panel-dark: "#191b26"
  panel-light: "#ffffff"
  control-dark: "#222534"
  control-light: "#edf0f6"
  input-dark: "#101219"
  input-light: "#f8f9fc"
  hover-dark: "#2b2f42"
  hover-light: "#e2e6f0"
  border-dark: "#2a2d3e"
  border-light: "#dbe0ea"
  border-strong-dark: "#3a3f56"
  border-strong-light: "#c3cbd9"
  text-dark: "#f3f4f9"
  text-light: "#14161f"
  text-muted-dark: "#9ca1b6"
  text-muted-light: "#596075"
  text-dim-dark: "#8b92a8"
  text-dim-light: "#626a7f"
  accent-violet-dark: "#7c5cff"
  accent-violet-light: "#6344f5"
  accent-blue-dark: "#3b82f6"
  accent-blue-light: "#2563eb"
  accent-emerald-dark: "#10b981"
  accent-emerald-light: "#059669"
  accent-amber-dark: "#f59e0b"
  accent-amber-light: "#d97706"
  accent-rose-dark: "#f43f5e"
  accent-rose-light: "#e11d48"
  accent-violet-hover-dark: "#8a6aff"
  accent-violet-hover-light: "#5738e9"
  on-accent-violet-dark: "#000000"
  on-accent-violet-light: "#ffffff"
  accent-tint: "#7c5cff1f"
  accent-tint-soft: "#7c5cff0d"
  success-dark: "#30c46c"
  success-light: "#0c6b4b"
  warning-dark: "#f5b83d"
  warning-light: "#a34907"
  error-dark: "#f05258"
  error-light: "#be2129"
  info-dark: "#38bdf8"
  info-light: "#0369a1"
  scrim: "#00000073"
  transparent: "#00000000"
typography:
  headline:
    fontFamily: "Segoe UI Variable Text"
    fontSize: "20px"
    fontWeight: 600
  title:
    fontFamily: "Segoe UI Variable Text"
    fontSize: "16px"
    fontWeight: 600
  body:
    fontFamily: "Segoe UI Variable Text"
    fontSize: "14px"
    fontWeight: 400
  button:
    fontFamily: "Segoe UI Variable Text"
    fontSize: "14px"
    fontWeight: 500
  label:
    fontFamily: "Segoe UI Variable Text"
    fontSize: "12px"
    fontWeight: 500
  overline:
    fontFamily: "Segoe UI Variable Text"
    fontSize: "12px"
    fontWeight: 600
rounded:
  sm: "4px"
  md: "6px"
  lg: "8px"
  xl: "12px"
  full: "9999px"
spacing:
  "0p5": "2px"
  "1": "4px"
  "1p5": "6px"
  "2": "8px"
  "2p5": "10px"
  "3": "12px"
  "3p5": "14px"
  "4": "16px"
  "5": "20px"
  "6": "24px"
  "8": "32px"
components:
  button-primary:
    backgroundColor: "{colors.accent-violet-dark}"
    textColor: "{colors.on-accent-violet-dark}"
    typography: "{typography.button}"
    rounded: "{rounded.md}"
    padding: "10px 20px"
  button-primary-hover:
    backgroundColor: "{colors.accent-violet-hover-dark}"
  button-secondary:
    backgroundColor: "{colors.control-dark}"
    textColor: "{colors.text-dark}"
    typography: "{typography.button}"
    rounded: "{rounded.md}"
    padding: "8px 16px"
  button-secondary-hover:
    backgroundColor: "{colors.hover-dark}"
  input:
    backgroundColor: "{colors.input-dark}"
    textColor: "{colors.text-dark}"
    typography: "{typography.body}"
    rounded: "{rounded.md}"
    padding: "9px 12px"
  panel:
    backgroundColor: "{colors.panel-dark}"
    textColor: "{colors.text-dark}"
    typography: "{typography.body}"
    rounded: "{rounded.lg}"
    padding: "20px"
  chip:
    backgroundColor: "{colors.control-dark}"
    textColor: "{colors.text-muted-dark}"
    typography: "{typography.label}"
    rounded: "{rounded.full}"
    padding: "4px 12px"
  nav-item-selected:
    backgroundColor: "{colors.panel-dark}"
    textColor: "{colors.text-dark}"
    typography: "{typography.body}"
    rounded: "{rounded.md}"
    padding: "5px 10px"
  drop-zone:
    backgroundColor: "{colors.accent-tint-soft}"
    textColor: "{colors.text-dark}"
    typography: "{typography.body}"
    rounded: "{rounded.xl}"
    padding: "32px 24px"
---

# Design System: GPDF Studio

## Overview

**Creative North Star: "The Private Workbench"**

GPDF Studio is a quiet, exact, native Windows workbench for everyday PDF jobs: tools laid out on a bench, the user's own files staying on their own machine, and one predictable place to finish the job. The interface is an Operate surface, so ambition shows as precision and restraint rather than spectacle — familiar desktop patterns, a clear hierarchy of surfaces, and nothing that competes with the document work happening in front of the user. The original file is never touched and every tool writes a separate output; the UI feels the same way, calm and non-destructive, with status feedback that says plainly what ran, what is running, and what failed.

The visual system is built from layered neutral surfaces in dark or light mode (following the Windows setting), a single user-chosen accent, and category color for scanning the tool families. Elevation comes from tone and hairline borders first; typography is one system family differentiated by size and weight; and the keyboard is a first-class citizen, with shortcuts shown on the tools they activate. Motion is limited to a short page fade-rise on tool change, honoured only when reduce-motion is off.

By construction the incumbent system rejects marketing chrome: no gradients, no cloud/account prompts, no heavy shadow everywhere, and no color-only meaning — status is always an icon plus a text message, and selection is always a fill, a border, or a tint plus a label.

**Key Characteristics:**

- Layered tonal surfaces (canvas, sidebar, panel, control, hover) with a recessed input surface, in dark/light pairs that follow the Windows theme.
- One user-selectable accent preset (violet default, plus blue, emerald, amber, rose, and the Windows system accent); the logo frame recolors to match at runtime.
- Category color for scanning: Edit & Organize/Home use the current accent, Protect & Optimize uses success green, Inspect uses info blue, Settings uses muted text.
- Small, dense, keyboard-legible type (12px labels to a 20px page title) in a single system family, with shortcut badges on the tools they trigger.
- Flat-first elevation: 1px borders and tonal steps carry structure; shadows are reserved for lift on hover and for floating overlays.

## Colors

A blue-cast neutral stack in two modes, one accent at a time, and four status colors calibrated for text contrast on the panel surface in both modes.

### Primary

- **Studio Violet** (#7c5cff dark / #6344f5 light): the default accent for primary actions, selection, focus, the logo frame, and Edit & Organize category marks. Hover lightens it by 14 per channel in dark mode (#8a6aff) and darkens it by 12 per channel in light mode (#5738e9); it is never a raw hardcoded hover.
- **Accent presets** (user-selectable, one active at a time): Blue (#3b82f6 / #2563eb), Emerald (#10b981 / #059669), Amber (#f59e0b / #d97706), Rose (#f43f5e / #e11d48), and System (the Windows accent color read from the registry, falling back to Studio Violet). Each preset has its own dark and light value; swatches in Settings show the dark value.
- **On-Accent** (computed per preset and mode, never assumed white): whichever of pure white or pure black contrasts more with the active accent — black on the dark-mode presets, white on Studio Violet light, for example. Always at least 4.5:1 against the accent it sits on.
- **Accent Tints** (accent at about 12% alpha for selected tiles and icon badges; accent at about 5% alpha for large subtle areas such as drop zones): tints track the active preset, so the violet hexes here (#7c5cff1f, #7c5cff0d) are the default-preset instances, not constants.

### Secondary

- **Category Semantics**: Protect & Optimize tools — Encrypt, Decrypt, Optimize — are marked in success green; Inspect tools — Info, Validate, Deep Inspect, Metadata — in info blue; Settings in muted text; everything else in the current accent. Category color appears on icon tiles, card hover borders, section dots, and overlay rows. It identifies the family; it does not replace the accent for actions.

### Neutral

Surfaces step from the deep canvas up through chrome and panels to interactive controls, while inputs step the other way, recessed below the panel:

- **Canvas** (#0b0c10 dark / #f3f5f9 light): the app background. In dark mode it is drawn at about 91% opacity over the Windows Mica backdrop so Mica breathes underneath; in light mode it is opaque.
- **Sidebar / Titlebar** (#12141c / #e8ebf2): window chrome and navigation rail.
- **Panel** (#191b26 / #ffffff): primary elevated card surface; the reference surface for contrast tests.
- **Control** (#222534 / #edf0f6): unselected buttons, segmented options, chips, and icon badges.
- **Input** (#101219 / #f8f9fc): recessed field surface, deliberately darker than the panel in dark mode and near-white in light mode.
- **Hover** (#2b2f42 / #e2e6f0): subtle fill for hovered neutral surfaces.
- **Border** (#2a2d3e / #dbe0ea) and **Border Strong** (#3a3f56 / #c3cbd9): 1px structural borders, and the higher-contrast borders used on inputs and interactive buttons.
- **Text** (#f3f4f9 / #14161f), **Text Muted** (#9ca1b6 / #596075), **Text Dim** (#8b92a8 / #626a7f): body text, secondary text, and the quietest text (directories, descriptions, disabled chips). Dim is calibrated, not casual gray — see the rule below.

### Status

Each status color is a text color on the panel surface and has a matching tint (status color at roughly 7–10% alpha, mode-dependent) for banner fills:

- **Success** (#30c46c / #0c6b4b): completed operations, valid page ranges, the QPDF-ready state, and the Protect & Optimize category.
- **Warning** (#f5b83d / #a34907): cautionary status text.
- **Error** (#f05258 / #be2129): failures, validation errors, and danger actions (danger icon buttons, the titlebar close button on hover).
- **Info** (#38bdf8 / #0369a1): running/processing state, recent-operations marks, and the Inspect category.

### Named Rules

**The Contrast Floor Rule.** Every text, muted/dim text, status, and on-accent pairing must measure at least 4.5:1 on its surface in both dark and light modes; dim text is calibrated to pass, not decorative gray.

**The Category Color Rule.** Category color identifies the tool family (Edit & Organize/Home: current accent; Protect & Optimize: success; Inspect: info; Settings: muted text) and never replaces the user's chosen accent for primary actions.

## Typography

**Display / Body / Label-Mono Fonts:** Segoe UI Variable Text (the Windows system UI family set on the shell root), used for everything — there is no separate display, mono, or label family. Differentiation comes from size and weight only; shortcut badges and technical detail boxes use the same family at label size. Line height is not tokenized in the app (GPUI derives it from the window text style), so no line-height values are prescribed here.

### Hierarchy

- **Headline** (20px, semibold, from the text_xl step): pinned page titles. One per screen.
- **Title** (16px, semibold, text_base): drop-zone labels and overlay headings.
- **Body** (14px, regular, text_sm): the default for inputs, file names, nav items, status messages, and descriptions.
- **Button** (14px, medium, text_sm at weight 500): all labeled buttons, toggles, and inline actions.
- **Label** (12px, medium, text_xs): field labels, hints, subtitles, shortcut badges, and secondary metadata under a primary line.
- **Overline** (12px, semibold, text_xs at weight 600): sidebar section headings and Home group headings, always in muted or dim text.

Sizes are GPUI's Tailwind-style steps at the default 16px rem: text_xs 12px, text_sm 14px, text_base 16px, text_xl 20px.

**The One-Family Rule.** All text, including shortcut badges and technical detail boxes, uses Segoe UI Variable Text; differentiation comes from size and weight only.

## Layout

A fixed-chrome desktop shell: a 42px custom titlebar, a navigation sidebar or chip rail, a pinned page header, and a scrolling workspace. The window opens at 1100×700 (or restores saved bounds at or above the 680×480 minimum) over the Windows Mica backdrop.

- **Shell grid:** titlebar on top; below it a row of sidebar plus main column. The main column stacks the pinned header (outside the scroll area, so it stays visible) over the scrollable workspace. Content inside both is a single centered column capped at 900px with 32px horizontal padding (8px steps: px_8) — wide windows add margin, not longer lines.
- **Sidebar:** 236px expanded; 64px compact rail (icon tiles with tooltips) when collapsed manually or when the viewport is at least 760px but under 1060px. Below 760px the sidebar is replaced by a horizontal chip rail under the titlebar. Settings is pinned in the sidebar footer below a 1px divider. Sidebar padding is 12px, with a 1px border on the inner edge.
- **Home grid:** tool cards lay out 3 per row at viewport width 1020px and up, 2 per row from 640px, otherwise 1. The titlebar search pill is 320px wide at viewport width 980px and up, otherwise 200px.
- **Page rhythm:** the workspace column stacks blocks with 16px gaps (gap_4). Panels pad 20px (p_5) with 12px internal gaps (gap_3); a section card title sits over a 1px bottom border with 8px padding below it. Rows use 8px or 10px gaps (gap_2, gap_2p5); labels sit 6px above their fields (gap_1p5).
- **Fields:** standard widths are tokenized — short numeric 180px, standard (passwords and ranges) 340px, wide (names and paths) 420px. Key/value rows pair a 170px muted label column with the value.
- **Overlays:** the Ctrl+K palette and the drop-file tool picker are 560px wide, anchored 64px from the top, with list areas capped at 360px tall (palette overall max 460px, drop picker max 520px). Toasts stack in the bottom corner (16px inset) at 350px wide, newest kept to at most 3 visible at once.
- **Scrollbar:** the workspace shows a custom 6px-wide pill thumb (minimum 28px tall) in dim text at partial alpha, turning accent on hover; the shared 400px-tall preview pane (`preview_pane` in `components/ui.rs`, used by Extract/Organize/Rotate) reuses the same thumb geometry on its 384px track.
- **Direction:** rows mirror for Arabic RTL (flex_row_reverse, border and toast sides flip, text aligns end). Note the shell currently forces English pending an Arabic rework — the mirroring infrastructure exists, but Arabic is not a shipped claim.

These widths are window-viewport breakpoints for a desktop app, not device breakpoints.

**The 900px Column Rule.** Tool pages live in a single centered column capped at 900px, regardless of window width; wide windows add breathing room, not longer lines.

## Elevation & Depth

Flat with tonal layering: structure comes from the surface stack (canvas → sidebar → panel → control → hover, with inputs recessed below the panel) and 1px borders. Shadows are a quiet ambient lift, never the structure. The modal scrim is black at about 45% alpha (the `scrim` token, `Theme::SCRIM`).

### Shadow Vocabulary

The app names three GPUI shadow steps; CSS equivalents (transcoded from the GPUI definitions in gpui-pre 0.3.15, via gpui-kit 0.12) are:

- **shadow_sm** (`0 1px 3px rgba(0,0,0,0.10), 0 1px 2px -1px rgba(0,0,0,0.10)`): primary buttons and focused text inputs only — static panels and Home cards are flat.
- **shadow_md** (`0 4px 6px -1px rgba(0,0,0,0.10), 0 2px 4px -2px rgba(0,0,0,0.10)`): tooltips and the drag-reorder preview.
- **shadow_lg** (`0 10px 15px -3px rgba(0,0,0,0.10), 0 4px 6px -4px rgba(0,0,0,0.10)`): floating layers only — the search palette, the drop picker, and toasts.

**The Tonal-First Rule.** Layer surfaces by tone and a 1px border first (canvas, sidebar, panel, control, hover; inputs recessed); reach for shadow only for lift on hover and for floating overlays.

## Shapes

Gently curved, consistently small radii; every interactive element except pills and circles uses the middle steps:

- **sm (4px):** Home-card and overlay shortcut badges, the file-size badge, and the Ctrl+K kbd badge (the pinned page-header shortcut badge uses md).
- **md (6px):** buttons, text inputs, nav items, icon buttons, icon tiles, segmented options, tooltips, and the details box inside error banners.
- **lg (8px):** panels and section cards, Home tool cards, file rows, thumbnail cards, status banners, the segmented group container, toasts, and picked-file icon tiles.
- **xl (12px):** drop zones, the Home quick-drop hero, and modal overlays (palette, drop picker).
- **full (pill/circle):** chips, toggle tracks and thumbs, circular icon badges (status and drop-zone icons), section dots, and the scrollbar thumb.

Borders are 1px solid in the border or border-strong tokens, flipping sides for RTL where the chrome meets the sidebar. The one exception is drop targets, which use a 1px dashed accent border (about 45% alpha for the drop zone, 40% for the Home hero, strengthening to about 65% on hover — never full-strength; the border style stays dashed). Icon tiles are rounded squares (24–40px depending on context) filled with their category or accent color at low alpha, borderless, with the glyph in the solid color.

**The Dashed-Means-Drop Rule.** A dashed border is reserved for drop targets (drop zones and the Home quick-drop hero); everything else is solid.

## Components

Standards live in `src/presentation/components/` (button, text_input, drop_zone, file_row, ui) and `src/presentation/theme.rs`; the shell, sidebar, titlebar, and home compose them. Colors below name tokens by role; each token has dark/light values above.

- **Primary Button** — the one accent-filled action per view. Accent fill and border, on-accent text, medium 14px label, 20px×10px padding, 6px radius, small shadow; hover shifts the accent (see Colors). The action variant swaps its leading icon for a loader while running.
- **Secondary Button** — the neutral counterpart: control fill, strong border, primary text, 16px×8px padding, 6px radius; hover moves to the hover fill. Icon buttons carry a 15px leading icon with an 8px gap and mirror in RTL.
- **Disabled Button State** — control fill at reduced alpha (0xaa), plain border, muted text, default cursor, no click handler and no hover change. Running actions stay primary-shaped but inert.
- **Icon Button** — a 30×30px square, 6px radius, control fill and border, 14px muted glyph, always with a tooltip. The danger variant uses error text and, on hover, the error tint fill with an error border.
- **Category Icon Tile** (`icon_tile` in `components/ui.rs`) — the tinted square that carries a tool's glyph: fill at the category/accent color at ~8% alpha, glyph in the solid color, no border. Large variants (40px, 8px radius) are Home cards and the page header; the small 26px palette-row variant uses 6px radius.
- **Status Badge** (`status_badge` in `components/ui.rs`) — the circular tinted disc with a centered status glyph that anchors every status banner (and Validate's verdict banner); size and tint follow the banner state.
- **Text Input** — recessed input surface, strong border, 6px radius, 12px×9px padding, 14px text; placeholder in muted text, caret a 2px accent bar shown only while focused. Focus switches the border to accent and adds the small shadow — that is the whole focus treatment. Masked (password) fields render bullets and never copy or cut to the clipboard.
- **Field Label** — 12px medium muted text, 6px above its field. Fields use the tokenized widths (180px short, 340px standard, 420px wide).
- **Toggle Switch** — a label row with a 40×22px pill track (accent when on, control with strong border when off) and a 14px circular thumb (white when on, muted when off) aligned to the active end; mirrors in RTL.
- **Segmented Group and Option** — a recessed container (input surface, 1px border, 8px radius, 4px padding, 4px gaps) holding options at 12px×6px padding and 6px radius. Selected: accent fill, on-accent text, semibold. Unselected: transparent, muted text; hover fills hover and darkens text to primary.
- **Panel and Section Card** — the standard bordered content card: panel surface, 1px border, 8px radius, 20px padding, flat (no shadow). The section-card variant adds a semibold 14px title over a 1px bottom border with 12px internal gaps.
- **Sidebar Nav Item** — full-width row, 10px horizontal and 5px vertical padding, 6px radius, 14px label. Selected: panel fill, border, primary text semibold, and a 24px category-tinted icon tile with the glyph in the category color. Unselected: transparent, muted text. Hover: hover fill and primary text. In the compact rail the label is replaced by a centered 30px tile (tinted when selected) with a tooltip.
- **Chip** (tool chip and page-range chip) — pill shape, 12px label. Selected tool chip: accent fill and border, on-accent semibold text. Unselected: control fill, strong border, muted text. Page-range chips (All/Odd/Even) are control-filled with a strong border and primary text, hovering to an accent border; a disabled chip (no page count known) has no pointer affordance and dim text.
- **Shortcut Badge** — a tiny key cap: control fill, 1px border, 4px radius, 12px muted (or dim, on Home cards) text such as `Ctrl+1` or `Ctrl+K`.
- **Drop Zone** — the signature intake surface: 12px radius, dashed accent border at partial alpha over the soft accent tint, 32px vertical and 24px horizontal padding. Centered: a 48px circular accent-tint badge with a 24px accent download glyph, a 16px semibold label, a 12px muted sublabel, and a 12px dim trust line ("Your original is never modified…") that only appears in this pre-file state. Hover deepens the tint to about 12% and strengthens the border (still dashed, never full-strength). The Home hero variant is the same language laid out horizontally at 24px padding with a 48px circular tile — deliberately the Home page's one loud surface, at full drop-zone strength.
- **Picked File Card** — a panel at 16px padding: 12px medium muted label, then a row with a 38px rounded accent-tint tile (18px accent file glyph), the file name semibold, a size badge (accent tint, 4px radius, 12px medium accent text), the directory path in 12px dim text, a secondary Change button, and a danger clear icon button.
- **File Row** (output/path picker) — label over a row pairing a recessed, strong-bordered readout box (12px×8px padding, 6px radius, placeholder in dim text) with a secondary Browse button.
- **Status Banners** — the shared run-state panel family, all 20px padding, 8px radius, 1px status-colored border at partial alpha over the matching tint, with a circular status badge and a text message (never color alone). Idle: renders nothing — the page header, drop zone / picked-file card, and the labelled primary action already say what to do next, so an always-on guidance card was removed as redundant. Running: info tint and border, 28px info-alpha circle with a 15px loader glyph, medium primary message, optional secondary Cancel beneath. Success: success tint/border, 28px circle (16px glyph), medium 14px success title — the same step as running/error, stated plainly rather than escalated — 12px muted subtitle, optional secondary Show in Folder. Error: error tint/border, 28px circle, medium error message, and an expandable details toggle (12px medium accent) revealing a recessed details box (12px padding, 6px radius, 12px muted text).
- **Page-Range Hint and Chips** — 12px feedback under a range field: muted while idle, error-colored with the parse message when invalid, success-colored with a page preview when valid. Quick-fill chips sit beside it (see Chip).
- **Thumbnail Card** — 150px wide panel tile (8px radius, 6px padding) with a 140×160px page image and a 12px page label below; selected state is an accent border with semibold accent label, and hover always promotes the border to accent.
- **Home Tool Card** — the launchpad tile: minimum 138px tall, 16px padding, panel surface, 1px neutral border at rest, 8px radius, flat (no shadow). Top row pairs a 40px category-tinted icon tile (20px glyph in the category color, the page-header tile size) with an optional shortcut badge; below, a semibold 16px title (the Title step) and a 12px muted description. Hover: border strengthens to a partial-alpha category color and fill becomes control — category color marks the card under the pointer, not at rest across the whole grid.
- **Home QPDF Status** — shown only while it needs attention, silent when healthy: a slim panel row (16px/12px padding) with a 15px status icon and a single 14px line (`Checking QPDF engine`, or `QPDF missing — click to configure`, error-colored when missing). Nothing is rendered when the engine is ready. Clicking the row opens Settings. No tool-count stat; the sidebar already shows the tools.
- **Titlebar** — 42px chrome bar in the sidebar surface with a 1px bottom border: sidebar toggle (28px hoverable icon), the accent-recolored logo at 28px, the semibold product name, a centered pill search field (input surface, strong border, 12px muted text, `Ctrl+K` badge; hover fills hover surface, accent border, primary text), and native-feeling window controls whose close button hovers to a full error fill with white glyph.
- **Search Palette and Drop Picker** — modal overlays over a 45% black scrim: a 560px panel (panel surface, strong border, 12px radius, large shadow) anchored 64px from the top. Tool rows are 12px×8px, 6px radius, with a 26px category-tinted icon tile, medium 14px title, 12px dim description, and an optional shortcut badge; hover and keyboard selection share the hover fill.
- **Toast** — bottom-corner notification: panel surface, 8px radius, 12px padding, large shadow, a 1px solid success or error border, a 16px status glyph, and a medium 14px message. At most three stack at once and each dismisses after 5 seconds.
- **Tooltip** — small floating label: panel surface, strong border, 6px radius, medium shadow, 8px×4px padding, 12px primary text. Used for icon buttons, nav tiles, and the sidebar toggle.
- **Key/Value Row** — the inspect-style metadata row: a fixed 170px muted 14px label beside a medium primary 14px value that truncates rather than wraps the row taller; mirrors in RTL.
- **Logo** — `assets/logo.svg` with its frame recolored to the current accent at runtime (cache-busted per accent value); rendered at 28px in the titlebar and 44px in the Home page header. The inset panel color inside the artwork stays fixed.

**The Recessed-Input Rule.** Inputs and segmented groups sit on the recessed input surface, never the panel surface, and signal focus with an accent border plus the small shadow — no glow beyond that.

## Do's and Don'ts

### Do:

- **Do** reach for Theme tokens with their dark/light pair (canvas, panel, control, input, borders, text steps) instead of hardcoding hex values in views.
- **Do** keep every text, status, and on-accent pairing at or above 4.5:1 in both modes — the Contrast Floor Rule is enforced by the theme tests.
- **Do** use the current accent (and its computed on-accent) for primary actions, selection, and focus; use category color only to identify tool families.
- **Do** pair status color with its icon and a written message in banners and toasts; never convey success, running, or failure by color alone.
- **Do** keep inputs on the recessed input surface with an accent border and small shadow on focus, at the tokenized field widths (180px, 340px, 420px).
- **Do** reserve dashed borders for drop targets and floating-layer shadows (large) for overlays and toasts; keep panels and Home cards flat (no shadow).
- **Do** show the keyboard shortcut as a badge where the shortcut applies (Ctrl+K search, Ctrl+1…9 tool jumps) and mirror rows, borders, and toasts for RTL.
- **Do** respect reduce-motion: page transitions are the only motion (160ms fade-rise) and they switch off with the setting.

### Don't:

- **Don't** invent new surface grays, accent hexes, or status colors in views — add or adjust a Theme token with both mode values and keep the contrast test green.
- **Don't** put primary text on the accent fill in white by habit: on-accent is computed per preset and mode (black on the dark presets, for instance).
- **Don't** use the panel surface for inputs or the input surface for cards; the recessed/elevated distinction is how fields read as fields.
- **Don't** add gradients, heavy drop shadows on static cards, or a second font family — hierarchy comes from size, weight, tone, and borders.
- **Don't** use a dashed border for anything that is not a drop target, or category color (success/info) as an action fill.
- **Don't** claim Arabic/RTL as shipped in new surfaces: the shell currently forces English pending the rework recorded in PRODUCT.md.
- **Don't** label the window-width breakpoints (760px, 1020px, 1060px) as device or mobile breakpoints; this is a desktop window that responds to its own size.
