---
design_system: apple
source_reference: VoltAgent/awesome-design-md (apple)
material_policy: gaussian-blur-floating-controls-and-matte-surfaces-no-liquid-glass
colors:
  light:
    canvas: "#f5f5f7"
    surface: "#ffffff"
    surface_subtle: "#fafafc"
    surface_recessed: "#ebebf0"
    ink_primary: "#1d1d1f"
    ink_secondary: "#6e6e73"
    ink_tertiary: "#86868b"
    accent: "#0071e3"
    accent_hover: "#0066cc"
    accent_tint: "rgba(0, 113, 227, 0.10)"
    hairline: "#d2d2d7"
    hairline_subtle: "#e5e5ea"
    success: "#248a3d"
    warning: "#b25000"
    danger: "#d70015"
    info: "#0071e3"
  dark:
    canvas: "#000000"
    surface: "#1d1d1f"
    surface_subtle: "#272729"
    surface_recessed: "#141416"
    ink_primary: "#f5f5f7"
    ink_secondary: "#a1a1a6"
    ink_tertiary: "#86868b"
    accent: "#2997ff"
    accent_hover: "#47a8ff"
    accent_tint: "rgba(41, 151, 255, 0.16)"
    hairline: "#38383a"
    hairline_subtle: "#2c2c2e"
    success: "#30d158"
    warning: "#ff9f0a"
    danger: "#ff453a"
    info: "#2997ff"
typography:
  display: "'SF Pro Display', 'PingFang SC', 'Segoe UI Variable Display', 'Microsoft YaHei UI', system-ui, -apple-system, sans-serif"
  body: "'SF Pro Text', 'PingFang SC', 'Segoe UI Variable Text', 'Microsoft YaHei UI', system-ui, -apple-system, sans-serif"
  mono: "'SF Mono', 'JetBrains Mono', 'Cascadia Code', ui-monospace, Consolas, monospace"
  scale:
    window_title: "20px / 600 / -0.02em"
    section_heading: "15px / 600 / -0.01em"
    body_default: "13px / 400 / 1.47"
    caption: "12px / 400 / 1.40"
    micro: "11px / 500 / 1.30"
radius:
  shell: "14px"
  card: "12px"
  control: "8px"
  pill: "9999px"
spacing:
  unit: "4px"
  sidebar_width: "240px"
  panel_padding: "20px"
  card_gap: "12px"
elevation:
  card_light: "0 1px 2px rgba(0, 0, 0, 0.04), 0 0 0 1px rgba(0, 0, 0, 0.06)"
  card_dark: "0 1px 2px rgba(0, 0, 0, 0.35), 0 0 0 1px rgba(255, 255, 255, 0.08)"
  floating_blur: "blur(20px) saturate(160%)"
  recess_inset_light: "inset 0 1px 2px rgba(0, 0, 0, 0.08)"
  recess_inset_dark: "inset 0 1px 2px rgba(0, 0, 0, 0.45)"
---

# RepoSync DESIGN.md (Apple Design System)

## 1. Overview / Visual Theme & Atmosphere

RepoSync adopts the **Apple** aesthetic codified in `VoltAgent/awesome-design-md`, adapted for a precision cross-platform developer utility running natively on Windows and macOS. The visual mood is calm, matte, and museum-clean: crisp neutral canvases (`#f5f5f7` in light mode, `#000000` / `#1d1d1f` in dark mode) recede quietly so repository health states, branch alignments, and one-click Git governance actions command immediate clarity. Decorative gradients and wet glossy Liquid Glass effects are strictly prohibited.

## 2. Color Palette & Semantic Roles

- **Light Canvas & Surfaces**: Page canvas `#f5f5f7`, primary matte cards `#ffffff`, secondary inspection surfaces `#fafafc`, recessed milled segments `#ebebf0`.
- **Dark Canvas & Surfaces**: Deep black canvas `#000000`, elevated matte cards `#1d1d1f`, secondary panels `#272729`, recessed tracks `#141416`.
- **Interactive Accent**: Apple Action Blue `#0071e3` (hover `#0066cc`) in light mode, `#2997ff` in dark mode; soft accent fill tint `rgba(0, 113, 227, 0.10)` / `rgba(41, 151, 255, 0.16)`.
- **Ink Hierarchy**: Primary `#1d1d1f` / `#f5f5f7`, secondary `#6e6e73` / `#a1a1a6`, tertiary `#86868b`.
- **Hairline Borders**: `#d2d2d7` / `#38383a` for structural separation, `#e5e5ea` / `#2c2c2e` for subtle inner dividers.
- **Semantic Git States**: Synced green (`#248a3d` / `#30d158`), Fast-forward / Info blue (`#0071e3` / `#2997ff`), Dirty / Squash-diverged amber (`#b25000` / `#ff9f0a`), Conflict / Blocked crimson (`#d70015` / `#ff453a`).

## 3. Typography Rules

- **Optical Sans Hierarchy**: `SF Pro Display` for prominent counts and view headings (tight negative tracking `-0.02em`), `SF Pro Text` (with `PingFang SC` / `Segoe UI Variable Text` CJK fallback) for operational labels and status descriptions (`1.47` line-height).
- **Monospace Telemetry**: `SF Mono` / `JetBrains Mono` / `Cascadia Code` with `font-variant-numeric: tabular-nums` exclusively for commit hashes, branch names, file diffs, ahead/behind counters, and timestamps.
- **Scale Table**:

| Role | Size | Weight | Tracking / Line Height |
| :--- | :--- | :--- | :--- |
| View Heading | `20px` | `600` | `-0.02em` / `1.2` |
| Section Title | `15px` | `600` | `-0.01em` / `1.3` |
| Body & Controls | `13px` | `400–500` | `0` / `1.47` |
| Metadata & Paths | `12px` | `400` | `0` / `1.4` |
| Status Pills & Hashes | `11px` | `500` | `0.01em` / `1.3` |

## 4. Component Stylings

- **Floating Gaussian-Blur Toolbar & Dock**: Top action bar and bottom bulk-operation bar use matte translucent surface (`rgba(255, 255, 255, 0.82)` light / `rgba(29, 29, 31, 0.82)` dark) with localized `backdrop-filter: blur(20px)` and a `1px` hairline border.
- **Repository Cards / List Rows**: Flat matte `#ffffff` / `#1d1d1f` surface, `12px` corner radius, crisp `1px` hairline border, zero loud hover scaling. Selected row uses subtle accent tint border.
- **Milled Recessed Segmented Controls**: Filter bars and Light/Dark/System theme selectors sit inside recessed tracks (`#ebebf0` / `#141416`, subtle inner shadow) with crisp elevated matte active thumbs.
- **Native `<dialog>` Modals**: Dry-Run preview, Commit/PR composer, Diff inspector, and Guardrail blockers use native HTML `<dialog>` (`showModal()`) with `overscroll-behavior: contain` and translucent matte backdrop.
- **Accessible Switch Controls**: Autostart and background auto-check toggles use native `<input type="checkbox" switch>` styled with Apple blue/green accent and `3:1` visible keyboard focus rings.

## 5. Layout Principles

- **Two-Pane Desktop Workbench**: Left `240px` matte navigation rail (Workspace overview, Filter states, Dual-Machine Leave/Arrive shortcuts, Auto-Check schedule & Settings) paired with a spacious right content canvas (`20px` outer padding, `12px` card rhythm).
- **Information Clarity Over Density**: Every repository row clearly presents name, current branch, ahead/behind pills, local dirty file count, and quick Git action buttons without requiring hidden right-click menus; clicking a row opens a clean right-hand or modal inspector for full Git controls (Commit, PR, Branch switch, Stash, Diff, History, Backup Rollback, Guardrail Hook Install).

## 6. Depth & Elevation

- **No Liquid Glass**: Never apply specular highlights, refractive multi-layer glass borders, wet lens gradients, or rainbow glows.
- **Three Quiet Planes**:
  1. Recessed canvas & segmented wells (`--bg-recessed` + `--recess-inset`).
  2. Crisp matte elevated cards (`--bg-surface` + `1px` hairline + subtle ambient shadow).
  3. Localized Gaussian-blur floating header & modal overlays (`backdrop-filter: blur(20px)`).

## 7. Do's and Don'ts

- **DO** respect OS Light/Dark color scheme by default via `<meta name="color-scheme" content="light dark">` and `light-dark()` tokens, with explicit `System / Light / Dark` override in Settings.
- **DO** use active Chinese verbs on all Git buttons (e.g., `拉取快进`、`按规范推送并合并 PR`、`对齐 pre-commit`、`一键开机自启`).
- **DON'T** use middle dots (`·`) as telemetry separators; use clean spacing or hairline pills.
- **DON'T** hide dangerous actions behind unlabeled icons; every destructive or remote-mutating action must show a Dry-Run preview or explicit confirmation.

## 8. Responsive & Window Behavior

- Minimum window size `960 × 640`, default `1180 × 760`, smoothly adapting down to narrow `760px` split-screen by collapsing sidebar labels while preserving every Git action control.
- Closing the main window minimizes quietly to the Windows/macOS system tray (configurable) so scheduled and idle auto-checks keep running seamlessly.

## 9. Agent Prompt Guide

Consume CSS custom properties defined in `src/styles/tokens.css` verbatim (`--bg-canvas`, `--bg-surface`, `--bg-recessed`, `--ink-primary`, `--ink-secondary`, `--accent`, `--hairline`, `--status-synced`, `--status-ff`, `--status-warn`, `--status-danger`). Never hardcode raw hex values in TSX components.
