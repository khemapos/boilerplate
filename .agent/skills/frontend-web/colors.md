# Color System

The Anachak color engine uses **OKLCH color space** for perceptually uniform scales, injected as CSS custom properties via `AppearanceStore.applyToDOM()`.

**Source**: `stores/appearance.ts` → `COLOR_PRESETS`, `applyToDOM()`

---

## Architecture

```
COLOR_PRESETS[preset].scale     ← 11-step OKLCH values (50–950)
        │
        ▼  applyToDOM()
:root {
  --app-accent-50:  oklch(...);
  --app-accent-100: oklch(...);
  ...
  --app-accent-950: oklch(...);
  --app-accent-hex: #3b82f6;    ← fallback hex
  --primary: var(--app-accent-500);
  --ring:    var(--app-accent-500);
}
        │
        ▼  consumed by
CSS:     var(--app-accent-500)
Tailwind: text-[var(--app-accent-500)]
color-mix: color-mix(in oklch, var(--app-accent-500) 10%, transparent)
```

---

## 12 Color Presets

Each preset has a `hex` (swatch preview) and an 11-step `scale` in OKLCH.

| Preset | Hex | Hue (°) | Character |
| --- | --- | --- | --- |
| `emerald` | `#10b981` | 162.48 | Fresh green |
| `violet` | `#8b5cf6` | 293.6 | Purple |
| `blue` | `#3b82f6` | 255.8 | Default accent |
| `rose` | `#f43f5e` | 12.6 | Warm red-pink |
| `amber` | `#f59e0b` | 84.4→30.0 | Golden (hue shifts) |
| `zinc` | `#71717a` | 264.4 | Neutral gray |
| `cyan` | `#06b6d4` | 195.4 | Cool aqua |
| `teal` | `#14b8a6` | 173.4 | Blue-green |
| `pink` | `#ec4899` | 350.4 | Hot pink |
| `orange` | `#f97316` | 55.0→18.0 | Warm (hue shifts) |
| `indigo` | `#6366f1` | 275.8 | Deep blue-violet |
| `lime` | `#84cc16` | 125.0→104.0 | Yellow-green |

### OKLCH Scale Structure

Every preset follows this lightness curve (`L` values):

| Step | L (lightness) | Role |
| --- | --- | --- |
| `50` | ~0.97 | Tinted background |
| `100` | ~0.93 | Hover bg, subtle fill |
| `200` | ~0.85 | Light borders |
| `300` | ~0.77 | Disabled text on dark |
| `400` | ~0.70 | **Dark-mode primary** (`--primary` in dark) |
| `500` | ~0.63 | **Light-mode primary** (`--primary` in light) |
| `600` | ~0.54 | Button hover, gradient end |
| `700` | ~0.45 | Strong text on light bg |
| `800` | ~0.37 | Heading text |
| `900` | ~0.29 | Near-black accent |
| `950` | ~0.18 | Darkest accent shade |

### Blue Example (full values)

```
--app-accent-50:  oklch(0.970 0.042 255.8)
--app-accent-100: oklch(0.929 0.082 255.8)
--app-accent-200: oklch(0.854 0.130 255.8)
--app-accent-300: oklch(0.770 0.167 255.8)
--app-accent-400: oklch(0.695 0.193 255.8)   ← dark-mode primary
--app-accent-500: oklch(0.623 0.214 255.8)   ← light-mode primary
--app-accent-600: oklch(0.540 0.196 255.8)   ← gradient end
--app-accent-700: oklch(0.452 0.164 255.8)
--app-accent-800: oklch(0.367 0.130 255.8)
--app-accent-900: oklch(0.288 0.096 255.8)
--app-accent-950: oklch(0.183 0.058 255.8)
--app-accent-hex: #3b82f6
```

### Custom Color Override

Users can input a hex code. This bypasses the scale and sets 400/500/600 to the same value:

```typescript
setCustomColor: (hex: string) => {
  root.style.setProperty("--app-accent-400", hex)
  root.style.setProperty("--app-accent-500", hex)
  root.style.setProperty("--app-accent-600", hex)
  root.style.setProperty("--app-accent-hex", hex)
}
```

---

## Surface Tokens

Set by `applyToDOM()` based on dark/light mode and shadow preset:

### Standard (md shadow)

| Token | Light | Dark |
| --- | --- | --- |
| `--surface-base` | `#f0f0f2` | `#0a0a0c` |
| `--surface-main` | `#fafafa` | `#111113` |
| `--surface-card` | `#ffffff` | `#18181b` |
| `--surface-border` | `#e4e4e7` | `#27272a` |
| `--surface-frame` | `#e4e4e7` | `#1e1e21` |

### Shadow-Specific Overrides

| Token | Neumorphic Light | Neumorphic Dark | Glass Light | Glass Dark | Sharp Dark |
| --- | --- | --- | --- | --- | --- |
| `--surface-base` | `#e4e4e7` | — | — | — | — |
| `--surface-card` | `#f0f0f2` | — | `rgba(255,255,255,0.6)` | `rgba(24,24,27,0.6)` | — |
| `--surface-border` | `#c4c4c8` | `#050505` | — | — | `#3f3f46` |
| `--surface-frame` | — | `#222225` | — | — | — |

### High Contrast Override

When `contrastMode === "high"`:
- Light: `--surface-border: #a1a1aa`
- Dark: `--surface-border: #3f3f46`

---

## `color-mix()` Patterns

The project uses `color-mix(in oklch, ...)` extensively for alpha-transparent accent tints. These are the established opacity tiers:

### Background Tints

| Percentage | Usage | Example |
| --- | --- | --- |
| `3%–4%` | Subtle hover on rows | `color-mix(in oklch, var(--app-accent-500) 4%, transparent)` |
| `6%–8%` | Soft tinted background | Active style bg, appearance header icon |
| `10%–12%` | Icon badge bg, pill bg | Avatar bg, stat icon bg, session badge |
| `15%` | Stronger fill | Tag bg, tinted border accent |
| `25%` | Shadow glow | Branch border glow |

### Border Tints

| Percentage | Usage |
| --- | --- |
| `15%` | Subtle accent border |
| `30%` | Active selection border, neumorphic active border |
| `40%` | Color swatch selection ring |
| `50%` | Preset card active border |

### Shadow/Glow Tints

| Percentage | Usage |
| --- | --- |
| `25%–35%` | Subtle box-shadow glow |
| `40%–50%` | Button glow, profile card shadow |
| `60%` | Active indicator glow, sidebar icon glow |

### Standard Recipes

```typescript
// Tinted background (most common)
background: "color-mix(in oklch, var(--app-accent-500) 10%, transparent)"

// Active selection style (from activeStyle() helper)
background: "color-mix(in oklch, var(--app-accent-500) 8%, transparent)"
borderColor: "color-mix(in oklch, var(--app-accent-500) 30%, transparent)"
boxShadow: "0 0 0 1px color-mix(in oklch, var(--app-accent-500) 8%, transparent)"

// Gradient with accent (profile section headers)
background: "linear-gradient(to right, color-mix(in oklch, var(--app-accent-500) 8%, transparent), var(--surface-card))"
borderColor: "color-mix(in oklch, var(--app-accent-500) 15%, var(--surface-border))"

// Accent glow shadow
boxShadow: "0 8px 24px -6px color-mix(in oklch, var(--app-accent-500) 50%, transparent)"

// Dreamy shadow (accent-tinted, via applyToDOM)
"0 8px 40px color-mix(in oklch, ${hex} 15%, transparent), 0 2px 12px color-mix(in oklch, ${hex} 8%, transparent)"
```

---

## Theme Presets

Bundled combinations exposed in the AppearancePanel "Presets" tab:

| Preset | Color | Shadow | Radius | Gradient Preview |
| --- | --- | --- | --- | --- |
| Ocean Blue | `blue` | `glass` | `lg` | `#667eea → #764ba2` |
| Sunset Glow | `orange` | `dreamy` | `xl` | `#f093fb → #f5576c → #ffd670` |
| Forest Mist | `emerald` | `md` | `md` | `#11998e → #38ef7d` |
| Neon Night | `violet` | `lg` | `lg` | `#a855f7 → #6366f1 → #06b6d4` |
| Rose Gold | `rose` | `dreamy` | `lg` | `#fecdd3 → #fb7185 → #9f1239` |
| Monochrome | `zinc` | `sharp` | `sm` | `#71717a → #27272a` |
| Cyber Punk | `pink` | `sharp` | `none` | `#ec4899 → #8b5cf6 → #06b6d4` |
| Earth Tone | `amber` | `sm` | `md` | `#92400e → #d97706 → #fbbf24` |
| Arctic Ice | `cyan` | `glass` | `xl` | `#a5f3fc → #22d3ee → #0891b2` |

Applying a preset sets 3 properties: `colorPreset`, `shadow`, and `radius`.

---

## Shadow Values (Complete)

Exact values from `SHADOW_VALUES` constant:

| Preset | Light | Dark |
| --- | --- | --- |
| `none` | `none` | `none` |
| `sm` | `0 1px 3px rgba(0,0,0,0.08), 0 1px 2px rgba(0,0,0,0.04)` | `0 1px 3px rgba(0,0,0,0.4), 0 1px 2px rgba(0,0,0,0.3)` |
| `md` | `0 4px 12px rgba(0,0,0,0.08), 0 2px 4px rgba(0,0,0,0.04)` | `0 4px 16px rgba(0,0,0,0.5), inset 0 1px 1px rgba(255,255,255,0.04)` |
| `lg` | `0 8px 24px rgba(0,0,0,0.10), 0 4px 8px rgba(0,0,0,0.05)` | `8px 8px 24px rgba(0,0,0,0.6), inset 0 1px 1px rgba(255,255,255,0.04)` |
| `xl` | `0 20px 48px rgba(0,0,0,0.14), 0 8px 16px rgba(0,0,0,0.06)` | `0 20px 60px rgba(0,0,0,0.8), inset 0 1px 1px rgba(255,255,255,0.05)` |
| `neumorphic` | `8px 8px 20px rgba(0,0,0,0.12), -2px -2px 10px rgba(255,255,255,0.8), inset 0 1px 1px rgba(255,255,255,0.9)` | `8px 8px 20px rgba(0,0,0,0.6), -2px -2px 10px rgba(255,255,255,0.02), inset 0 1px 1px rgba(255,255,255,0.05)` |
| `glass` | `0 8px 32px rgba(0,0,0,0.06), 0 2px 8px rgba(0,0,0,0.03)` | `0 8px 32px rgba(0,0,0,0.4), 0 2px 8px rgba(0,0,0,0.2)` |
| `sharp` | `4px 4px 0 rgba(0,0,0,0.1), 1px 1px 0 rgba(0,0,0,0.05)` | `4px 4px 0 rgba(0,0,0,0.6), 1px 1px 0 rgba(0,0,0,0.4)` |
| `dreamy` | `0 8px 40px rgba(0,0,0,0.06), 0 2px 12px rgba(0,0,0,0.03)` + accent tint | same + accent tint |

### Neumorphic Extra Tokens

```typescript
// Set when shadow === "neumorphic"
"--shadow-inset":        isDark ? "inset 0 5px 15px rgba(0,0,0,0.8)" : "inset 0 5px 15px rgba(0,0,0,0.06)"
"--shadow-card-gradient": isDark ? "linear-gradient(to bottom right, #27272a, #18181b)" : "linear-gradient(to bottom right, #ffffff, #f0f0f2)"
```

---

## Radius System

| Preset | Base (`--radius`) |
| --- | --- |
| `none` | `0rem` |
| `sm` | `0.25rem` |
| `md` | `0.5rem` |
| `lg` | `0.625rem` |
| `xl` | `1rem` |

### Derived Radius Tokens

Computed from the base:

| Token | Formula | `lg` example |
| --- | --- | --- |
| `--app-radius-xs` | `max(2px, base × 0.3)` | ~3px |
| `--app-radius-sm` | `max(3px, base × 0.6)` | ~6px |
| `--app-radius-md` | `base` | 10px |
| `--app-radius-lg` | `base + 4px` | 14px |
| `--app-radius-xl` | `base + 8px` | 18px |
| `--app-radius-card` | `base + 8px` | 18px |

When `none`: all derived values = `0px`.

---

## Data Attributes

`applyToDOM()` sets these on `<html>` for CSS selector targeting:

```
data-preset="blue"
data-radius="lg"
data-shadow="md"
data-density="default"
data-sidebar="flush"
data-font="geist"
data-animation="normal"
data-contrast="normal"
data-sidebar-theme="dark"
data-header-theme="light"
data-skin=""
```

### CSS Targeting Example

```css
:root.dark[data-shadow='neumorphic'] {
  --surface-card-bg: linear-gradient(to bottom right, #27272a, #18181b);
  --surface-sidebar-bg: linear-gradient(to bottom, #222225, #151517);
}
```

---

## Using Colors in Components

### ✅ Correct patterns

```tsx
// Theme-reactive accent
style={{ color: "var(--app-accent-500)" }}

// Tinted accent background
style={{ background: "color-mix(in oklch, var(--app-accent-500) 10%, transparent)" }}

// Surface-aware card
style={{ backgroundColor: "var(--surface-card)", borderColor: "var(--surface-border)" }}

// Accent gradient button
style={{ background: "linear-gradient(to bottom, var(--app-accent-400), var(--app-accent-600))" }}

// Dark-mode aware primary
// applyToDOM wires: --primary = dark ? accent-400 : accent-500
style={{ color: "var(--primary)" }}
```

### ❌ Anti-patterns

```tsx
// Never hardcode accent colors
style={{ color: "#3b82f6" }}          // ← breaks when preset changes

// Never use Tailwind color utilities for accents
className="text-blue-500"             // ← not theme-reactive

// Never use rgba for accent tints
style={{ background: "rgba(59,130,246,0.1)" }}  // ← use color-mix
```

### Semantic Danger/Warning Colors

For non-accent semantics, hardcoded values are acceptable:

```tsx
// Danger zone
className="text-red-500 bg-red-500/[0.08]"

// Warning
style={{ background: "color-mix(in oklch, #f59e0b 8%, transparent)" }}
```

---

## Other Tokens Set by `applyToDOM()`

| Token | Source | Example |
| --- | --- | --- |
| `--app-font-body` | `FONT_STACKS[fontFamily]` | `'Geist Variable', ...` |
| `--app-font-heading` | Same as body | `'Geist Variable', ...` |
| `--app-font-size` | `fontSize` setting | `16px` |
| `--density-space` | `DENSITY_VARS[density]` | `1` |
| `--density-text` | `DENSITY_VARS[density]` | `1rem` |
| `--app-animation` | `ANIMATION_VARS[speed]` | `1` |
| `--app-transition-fast` | `150ms × multiplier` | `150ms` |
| `--app-transition-normal` | `300ms × multiplier` | `300ms` |
| `--app-transition-slow` | `500ms × multiplier` | `500ms` |
| `--app-scale` | `interfaceScale` | `1` |
| `--app-contrast` | `contrastMode` | `normal` |
| `--app-sidebar-width` | `sidebarWidth` | `243px` |
| `--app-sidebar-collapsed` | `sidebarCollapsedWidth` | `80px` |
| `--app-header-height` | `headerHeight` | `56px` |
| `--app-tab-height` | `tabHeight` | `40px` |
| `--app-footer-height` | `footerHeight` | `56px` |
