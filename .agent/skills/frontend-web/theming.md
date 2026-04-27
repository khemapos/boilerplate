# Theming System

## Architecture

```
useAppearanceStore.update("colorPreset", "violet")
    │
    ▼
applyToDOM(settings)
    │
    ▼
document.documentElement.style.setProperty("--app-accent-500", "oklch(...)")
    │
    ▼
CSS: background-color: var(--surface-card)  ← reactive
```

---

## CSS Custom Properties Written by `applyToDOM()`

### Accent Colors (per preset, 11 steps)

`--app-accent-50` through `--app-accent-950` plus `--app-accent-hex`

### Surface Tokens (dark/light aware)

| Token | Light | Dark | Purpose |
| --- | --- | --- | --- |
| `--surface-base` | `#f0f0f2` | `#0a0a0c` | Page background |
| `--surface-main` | `#fafafa` | `#111113` | Secondary background |
| `--surface-card` | `#ffffff` | `#18181b` | Card/panel fill |
| `--surface-border` | `#e4e4e7` | `#27272a` | Border color |
| `--surface-frame` | `#e4e4e7` | `#1e1e21` | Frame/divider |

**Neumorphic overrides:**
- Light: `--surface-base` → `#e4e4e7`, `--surface-card` → `#f0f0f2`
- Dark: `--surface-border` → `#050505`

**Glass overrides:**
- Light: `--surface-card` → `rgba(255,255,255,0.6)`
- Dark: `--surface-card` → `rgba(24,24,27,0.6)`

### Semantic Text Colors

| Token | Light | Dark |
| --- | --- | --- |
| `--text-primary` | `#18181b` | `#fafafa` |
| `--text-secondary` | `#71717a` | `#a1a1aa` |
| `--text-tertiary` | `#a1a1aa` | `#71717a` |

### Layout Dimensions

`--app-sidebar-width`, `--app-sidebar-collapsed`, `--app-header-height`, `--app-tab-height`, `--app-footer-height`

### Radius (derived from base)

`--radius`, `--app-radius-xs`, `--app-radius-sm`, `--app-radius-md`, `--app-radius-lg`, `--app-radius-xl`, `--app-radius-card`

### Typography

`--app-font-body`, `--app-font-heading`, `--app-font-size`

### Density & Animation

`--density-space`, `--density-text`, `--app-animation`, `--app-transition-fast/normal/slow`

### Data Attributes on `<html>`

`data-preset`, `data-radius`, `data-shadow`, `data-density`, `data-sidebar`, `data-font`, `data-animation`, `data-contrast`, `data-sidebar-theme`, `data-header-theme`, `data-skin`

---

## Color Presets (12)

All scales use **OKLCH** for perceptual uniformity. Each preset has 11 steps (50–950) plus a `hex` swatch.

| Preset | Hex | Hue |
| --- | --- | --- |
| `emerald` | `#10b981` | 162.48 |
| `violet` | `#8b5cf6` | 293.6 |
| `blue` | `#3b82f6` | 255.8 |
| `rose` | `#f43f5e` | 12.6 |
| `amber` | `#f59e0b` | 84.4 |
| `zinc` | `#71717a` | 264.4 |
| `cyan` | `#06b6d4` | 195.4 |
| `teal` | `#14b8a6` | 173.4 |
| `pink` | `#ec4899` | 350.4 |
| `orange` | `#f97316` | 55.0 |
| `indigo` | `#6366f1` | 275.8 |
| `lime` | `#84cc16` | 125.0 |

### Scale Example (Blue)

```
50:  oklch(0.970 0.042 255.8)   ← lightest
100: oklch(0.929 0.082 255.8)
200: oklch(0.854 0.130 255.8)
300: oklch(0.770 0.167 255.8)
400: oklch(0.695 0.193 255.8)   ← accent-400 (active states)
500: oklch(0.623 0.214 255.8)   ← accent-500 (primary)
600: oklch(0.540 0.196 255.8)   ← accent-600 (gradient endpoint)
700: oklch(0.452 0.164 255.8)
800: oklch(0.367 0.130 255.8)
900: oklch(0.288 0.096 255.8)
950: oklch(0.183 0.058 255.8)   ← darkest
```

### How accent colors are wired

```typescript
// In applyToDOM():
root.style.setProperty("--app-accent-hex", preset.hex)
root.style.setProperty("--primary", isDark ? preset.scale["400"] : preset.scale["500"])
root.style.setProperty("--ring", isDark ? preset.scale["400"] : preset.scale["500"])
```

---

## Shadow Presets (9)

| Preset | Light Shadow | Dark Shadow |
| --- | --- | --- |
| `none` | `none` | `none` |
| `sm` | `0 1px 3px rgba(0,0,0,0.08)` | `0 1px 3px rgba(0,0,0,0.4)` |
| `md` | `0 4px 12px rgba(0,0,0,0.08)` | `0 4px 16px rgba(0,0,0,0.5)` |
| `lg` | `0 8px 24px rgba(0,0,0,0.10)` | `8px 8px 24px rgba(0,0,0,0.6)` |
| `xl` | `0 20px 48px rgba(0,0,0,0.14)` | `0 20px 60px rgba(0,0,0,0.8)` |
| `neumorphic` | See [Neumorphic section](#neumorphic-mode) | See below |
| `glass` | `0 8px 32px rgba(0,0,0,0.06)` + backdrop blur | + `rgba(0,0,0,0.4)` |
| `sharp` | `4px 4px 0 rgba(0,0,0,0.1)` (offset, no blur) | `4px 4px 0 rgba(0,0,0,0.6)` |
| `dreamy` | Accent-tinted via `color-mix()` | See below |

---

## Neumorphic Mode

The neumorphic shadow preset creates a **soft extruded UI** with inset/outset shadow pairs and gradient backgrounds.

### CSS Variables (set by `styles.css`)

```css
/* Dark neumorphic */
:root.dark[data-shadow='neumorphic'] {
  --surface-card-bg: linear-gradient(to bottom right, #27272a, #18181b);
  --surface-sidebar-bg: linear-gradient(to bottom, #222225, #151517);
}

/* Light neumorphic */
:root[data-shadow='neumorphic']:not(.dark) {
  --surface-card-bg: linear-gradient(to bottom right, #ffffff, #f0f0f2);
  --surface-sidebar-bg: linear-gradient(to bottom, #f5f5f7, #e8e8ec);
}
```

### Card Shadow (applied via JS)

```typescript
// applyToDOM() for neumorphic:
"--shadow-card":
  light → "8px 8px 20px rgba(0,0,0,0.12), -2px -2px 10px rgba(255,255,255,0.8),
            inset 0 1px 1px rgba(255,255,255,0.9)"
  dark  → "8px 8px 20px rgba(0,0,0,0.6), -2px -2px 10px rgba(255,255,255,0.02),
            inset 0 1px 1px rgba(255,255,255,0.05)"

// Inset shadow for main content area:
"--shadow-inset":
  light → "inset 0 5px 15px rgba(0,0,0,0.06)"
  dark  → "inset 0 5px 15px rgba(0,0,0,0.8)"
```

### Neumorphic Surface Overrides

| Token | Light | Dark |
| --- | --- | --- |
| `--surface-base` | `#e4e4e7` | `#0a0a0c` |
| `--surface-card` | `#f0f0f2` | `#18181b` |
| `--surface-border` | `#c4c4c8` | `#050505` |

### Neumorphic Sidebar Styling

The sidebar primary rail has a special neumorphic edge shadow:

```typescript
// In DashboardSidebar (isNeumorphic && !isFloating):
borderRight: "1px solid var(--surface-border)"
boxShadow:
  dark  → "4px 0 15px rgba(0,0,0,0.6), inset -1px 0 0 rgba(255,255,255,0.02)"
  light → "4px 0 15px rgba(0,0,0,0.08), inset -1px 0 0 rgba(255,255,255,0.8)"
```

### Neumorphic Button States (PrimaryIconButton)

**Active** — pressed-in effect:

```typescript
background: isDark ? "#0a0a0c" : "#e8e8ec"
border: "1px solid color-mix(in oklch, var(--app-accent-500) 30%, transparent)"
boxShadow:
  dark  → "inset 0 3px 6px rgba(0,0,0,0.8), 0 1px 0 rgba(255,255,255,0.05)"
  light → "inset 0 3px 6px rgba(0,0,0,0.1), 0 1px 0 rgba(255,255,255,0.9)"
```

**Resting** — raised pill:

```typescript
background:
  dark  → "linear-gradient(to bottom, #2a2a2d, #1c1c1f)"
  light → "linear-gradient(to bottom, #ffffff, #f0f0f2)"
border:
  dark  → "1px solid #050505"
  light → "1px solid #d4d4d8"
boxShadow:
  dark  → "0 4px 6px rgba(0,0,0,0.5), inset 0 1px 1px rgba(255,255,255,0.1)"
  light → "0 4px 6px rgba(0,0,0,0.06), inset 0 1px 1px rgba(255,255,255,0.9)"
```

---

## Dreamy Shadow Mode

Uses `color-mix()` to tint the card shadow with the active accent color:

```typescript
const dreamyShadow = `
  0 8px 40px color-mix(in oklch, ${preset.hex} ${isDark ? "20%" : "15%"}, transparent),
  0 2px 12px color-mix(in oklch, ${preset.hex} ${isDark ? "12%" : "8%"}, transparent)
`
```

This creates a soft glow effect matching the active color preset.

---

## Glass Shadow Mode

Glass mode sets the card to a semi-transparent fill with backdrop blur:

```css
/* Card container in _app.tsx */
backdropFilter: "blur(24px)"
WebkitBackdropFilter: "blur(24px)"

/* Surface overrides */
--surface-card: rgba(255, 255, 255, 0.6)   /* light */
--surface-card: rgba(24, 24, 27, 0.6)      /* dark */
```

---

## SVG Icon System (Sidebar Pattern)

The sidebar uses a **raw SVG path registry** instead of an icon library. This is the standard pattern for navigation icons.

### Architecture

```typescript
// dashboard-sidebar.tsx — inline SVG registry
const navIconSvg: Record<string, string> = {
  dashboard: '<path opacity="0.5" d="..." .../><path d="..." .../>',
  profile:   '<circle .../><path opacity="0.5" d="..." .../>',
  shield:    '<path opacity="0.5" d="..." .../><path d="..." .../>',
  // ...
}
```

### Rendering

```tsx
<svg width="22" height="22" viewBox="0 0 24 24" fill="none"
  dangerouslySetInnerHTML={{ __html: navIconSvg[icon] || "" }}
/>
```

### Design Rules

1. **ViewBox**: Always `0 0 24 24`
2. **Render size**: `width="22" height="22"` on the `<svg>` element
3. **Stroke-based**: All icons use `stroke="currentColor"` (no fills)
4. **Stroke width**: `stroke-width="1.8"` (primary elements), `stroke-width="2"` (emphasis)
5. **Depth via opacity**: Background/container paths use `opacity="0.5"`, foreground detail paths use `opacity="1"` (default)
6. **Color via `currentColor`**: Icon color is controlled by the parent's CSS `color` property
7. **Line caps**: `stroke-linecap="round"` and `stroke-linejoin="round"` for soft endpoints
8. **No fills**: Icons are outline-only; depth is conveyed via opacity layering, not solid fills

### Available Icons

| Key | Description | Paths |
| --- | --- | --- |
| `dashboard` | House with chimney line | 2 paths: house body (0.5) + vertical line (1.0) |
| `profile` | Person avatar | circle head + body arc (0.5) |
| `shield` | Shield with checkmark | shield body (0.5) + checkmark path (1.0) |
| `sessions` | Monitor with clock | rounded rect (0.5) + clock hands (1.0) |
| `admin` | Shield with info icon | shield body (0.5) + exclamation mark (1.0) |
| `settings` | Gear cog | inner circle (1.0) + gear teeth path (0.5) |
| `logout` | Door with arrow | door panel (0.5) + arrow path (1.0) |
| `company` | Storefront | awning + shelves (0.5) + pillars (1.0) |

### Adding a New Icon

```typescript
// 1. Design the icon paths in a 24×24 viewBox
// 2. Add to the navIconSvg registry:
const navIconSvg: Record<string, string> = {
  // ... existing icons ...
  invoice: '<path opacity="0.5" d="M4 4h16v16H4z" stroke="currentColor" stroke-width="1.8"/>'
         + '<path d="M8 9h8M8 13h5" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"/>',
}

// 3. Reference by key in the NavSection:
{ key: "invoices", to: "/invoices", icon: "invoice", label: t("nav.invoices") }
```

### Why Not HugeIcons?

The sidebar uses raw SVG for these reasons:
- **Neumorphic styling** — `PrimaryIconButton` needs precise control over `boxShadow`, `background`, and `border` per shadow mode. Raw SVGs avoid extra wrapper complexity.
- **Opacity layering** — The dual-path `opacity="0.5"` pattern creates depth that library icons don't provide.
- **Bundle size** — Only 8 icon paths vs importing the full HugeIcons package.
- **HugeIcons** is still used for page content, header actions, and other UI — just not the sidebar rail.

---

## Dark Mode

Toggle via View Transitions API (`lib/view-transition.ts`):

```tsx
import { applyThemeWithTransition } from "@/lib/view-transition"

// Circular-reveal animation from click origin
applyThemeWithTransition("dark", event)
```

### How it works

1. Check `startViewTransition` API support
2. Calculate radius from click position via `Math.hypot()`
3. Going to dark = **circle contracts** (old snapshot shrinks)
4. Going to light = **circle expands** (new snapshot grows)
5. CSS `::view-transition-old(root)` / `::view-transition-new(root)` with `clip-path` animation
6. Duration: **1800ms** with `cubic-bezier(0.22, 1, 0.36, 1)` easing

The store watches dark mode via `MutationObserver` on `<html class="dark">` and re-applies all CSS vars.

---

## Using Theme Tokens in Components

```tsx
// Inline styles (for dynamic values)
<div style={{ backgroundColor: "var(--surface-card)" }}>

// Tailwind (for static tokens)
<div className="bg-[var(--surface-card)] rounded-[var(--app-radius-card)]">

// Data attribute selectors in CSS
[data-sidebar-theme="dark"] .sidebar { background: #111; }
```

---

## Khmer Font Fallback

When `document.documentElement.lang === "km"` and a non-Khmer font is selected, `applyToDOM()` auto-injects `'Noto Sans Khmer'` as a fallback in the font stack.

Available Khmer fonts: `notokhmer`, `battambang`, `kantumruy`, `hanuman`, `dangrek`
