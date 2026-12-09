---
design_system: apple-liquid-glass
source_reference: VoltAgent/awesome-design-md (apple)
material_policy: performance-first-apple-liquid-glass
colors:
  light:
    canvas_base: "#eef2f8"
    glass_surface: "rgba(255, 255, 255, 0.66)"
    glass_surface_strong: "rgba(255, 255, 255, 0.78)"
    glass_card: "rgba(255, 255, 255, 0.72)"
    glass_recessed: "rgba(118, 118, 128, 0.11)"
    glass_border: "rgba(255, 255, 255, 0.72)"
    glass_border_outer: "rgba(15, 23, 42, 0.08)"
    specular_top: "rgba(255, 255, 255, 0.88)"
    ink_primary: "#1d1d1f"
    ink_secondary: "#515158"
    ink_tertiary: "#7c7c84"
    accent: "#0071e3"
    accent_hover: "#0060c7"
    accent_tint: "rgba(0, 113, 227, 0.14)"
    success: "#1f8a3c"
    warning: "#b25000"
    danger: "#d70015"
  dark:
    canvas_base: "#080b12"
    glass_surface: "rgba(28, 30, 38, 0.62)"
    glass_surface_strong: "rgba(32, 34, 44, 0.78)"
    glass_card: "rgba(38, 40, 50, 0.60)"
    glass_recessed: "rgba(0, 0, 0, 0.34)"
    glass_border: "rgba(255, 255, 255, 0.14)"
    glass_border_outer: "rgba(255, 255, 255, 0.10)"
    specular_top: "rgba(255, 255, 255, 0.22)"
    ink_primary: "#f5f5f7"
    ink_secondary: "#b4b4bc"
    ink_tertiary: "#868690"
    accent: "#2997ff"
    accent_hover: "#4ca9ff"
    accent_tint: "rgba(41, 151, 255, 0.20)"
    success: "#30d158"
    warning: "#ff9f0a"
    danger: "#ff453a"
typography:
  display: "-apple-system, BlinkMacSystemFont, 'Segoe UI Variable Display', 'Segoe UI', 'PingFang SC', 'Hiragino Sans GB', 'Microsoft YaHei UI', system-ui, sans-serif"
  body: "-apple-system, BlinkMacSystemFont, 'Segoe UI Variable Text', 'Segoe UI', 'PingFang SC', 'Hiragino Sans GB', 'Microsoft YaHei UI', system-ui, sans-serif"
  mono: "ui-monospace, 'SF Mono', Menlo, Monaco, 'Cascadia Code', 'JetBrains Mono', Consolas, monospace"
radius:
  shell: "18px"
  card: "16px"
  control: "10px"
  pill: "9999px"
elevation:
  glass_blur: "blur(22px) saturate(185%)"
  glass_shadow_light: "0 10px 30px -12px rgba(15, 23, 42, 0.12), inset 0 1px 0 rgba(255, 255, 255, 0.88)"
  glass_shadow_dark: "0 14px 36px -12px rgba(0, 0, 0, 0.55), inset 0 1px 0 rgba(255, 255, 255, 0.20)"
---

# RepoSync DESIGN.md (Apple Liquid Glass Edition)

## 1. Overview / Visual Theme & Atmosphere

RepoSync v0.3.0 adopts **Apple Liquid Glass** aesthetics (macOS Tahoe / iOS 26 visual language aligned with `VoltAgent/awesome-design-md` Apple tokens) engineered under a strict **Performance-First 60fps budget**. Translucent frosted surfaces with crisp specular rim highlights float cleanly above a calm, static ambient mesh canvas, keeping one-click dual-machine Git governance effortless and visually refined.

## 2. Color Palette & Semantic Roles

- **Static Ambient Mesh Canvas**: Soft glacial light wash (`#eef2f8` with gentle Apple sky-blue and mint ambient gradients) in Light Mode; deep obsidian midnight (`#080b12` with restrained sapphire/indigo ambient depth) in Dark Mode.
- **Liquid Glass Planes**: Translucent glass shells (`rgba(255,255,255,0.66)` light / `rgba(28,30,38,0.62)` dark) edged by inner specular top highlights and hairline glass borders.
- **Apple Interactive Accent**: `#0071e3` (light) / `#2997ff` (dark) for the signature One-Click Smart Sync hero pill and primary actions.
- **Semantic Health Tones**: Synced emerald (`#1f8a3c` / `#30d158`), Fast-forward sky (`#0071e3` / `#2997ff`), Dirty/Pending amber (`#b25000` / `#ff9f0a`), Conflict/Guardrail crimson (`#d70015` / `#ff453a`).

## 3. Typography Rules

- `SF Pro Display` for hero sync status & numeric summaries (`-0.025em` tracking, `tabular-nums`), `SF Pro Text` + `PingFang SC` / `Segoe UI Variable Text` for crisp Chinese controls (`1.47` line-height), and `SF Mono` for branch pills, hashes, and diffs.

## 4. Component Stylings

- **Hero Smart Sync Glass Bar**: Prominent one-click command deck at the top of the Workbench with a single primary **"一键智能同步全部"** pill CTA, live summary pills, and secondary Arrive/Leave shortcuts.
- **Bounded Glass Chrome**: Sidebar, sticky topbar, inspector drawer, and native `<dialog>` modals apply `backdrop-filter: blur(22px) saturate(185%)` with specular top rim highlights.
- **High-Clarity Repo Cards**: Crisp translucent glass-tint cards (`16px` radius) inside scroll panes avoid redundant per-card heavy backdrop filters to guarantee silky 60fps scrolling, displaying **one smart contextual primary action button** per card.

## 5. Layout Principles

- **Two-Mode Progressive Disclosure**: Effortless one-click hero sync on top + clean side-by-side repo list and contextual inspector drawer (kept side-by-side down to `820px` for HiDPI laptops), keeping advanced Git controls one click away without cluttering daily flows.

## 6. Depth, Elevation & Performance Budget

- **GPU Compositing Discipline**: Animate only `transform` and `opacity` (never blur radius or layout box properties). Keep ambient canvas radial gradients static (`pointer-events: none`) and cap `backdrop-filter` layers to top-level chrome shells and dialogs.

## 7. Do's and Don'ts

- **DO** support `System / Light / Dark` seamlessly via `<meta name="color-scheme">` and `light-dark()`.
- **DO** keep every action button written in plain, active Chinese with a Dry-Run preview before batch mutations.
- **DON'T** stack nested `backdrop-filter` layers inside long scroll lists or use middle dots (`·`) as telemetry separators.

## 8. Responsive & Window Behavior

- Default `1280 × 820`, minimum `920 × 620`, smoothly preserving side-by-side split view on HiDPI Windows/macOS displays and minimizing cleanly to the system tray on close.

## 9. Agent Prompt Guide

Consume semantic variables from `src/styles/tokens.css` (`--glass-surface`, `--glass-card`, `--glass-border`, `--specular-top`, `--accent`, `--ink-primary`, `--status-*`) verbatim across all components.
