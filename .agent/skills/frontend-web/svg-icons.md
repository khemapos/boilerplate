# SVG Icon System

The Anachak dashboard uses **inline SVG path registries** — not an icon library — for all navigation, tab, and panel icons. This gives precise control over stroke weight, opacity layering, and theme-reactive coloring.

---

## Architecture

```
navIconSvg: Record<string, string>   ← raw SVG inner-HTML strings
    │
    ▼  dangerouslySetInnerHTML
<svg width="22" height="22" viewBox="0 0 24 24" fill="none">
  <!-- paths injected here -->
</svg>
    │
    ▼  color via CSS
stroke="currentColor"  ← inherits parent's `color` property
```

### Files Using This Pattern

| File | Registry Variable | Render Size | Purpose |
| --- | --- | --- | --- |
| `dashboard-sidebar.tsx` | `navIconSvg` | 22×22 | Primary icon rail + secondary panel |
| `dashboard-header.tsx` | `navIconSvg` (duplicated) | 15×15 (tabs), 14×14 (dropdown) | Tab bar icons |
| `appearance-panel.tsx` | `PANEL_TAB_SVGS` | 13×13 | Panel tab bar |

---

## Design Specification

### Canvas & Grid

- **ViewBox**: Always `0 0 24 24`
- **Grid unit**: 1px (icons designed on a 24×24 pixel grid)
- **Safe zone**: Keep strokes ≥1px from edges (effective 22×22 drawing area)

### Stroke Rules

| Element | `stroke-width` | Notes |
| --- | --- | --- |
| Primary body/container | `1.8` | Standard for all outline shapes |
| Detail/emphasis paths | `2` | Used on exclamation marks, arrow tips |
| Small utility icons (12–14px render) | `2` – `2.5` | Compensates for small render size |
| Inline action icons (close, plus) | `2.5` | Bold for visibility at 11–14px |

### Color System

```
stroke="currentColor"   ← ALWAYS (never hardcode a color)
fill="none"             ← DEFAULT (stroke-only icons)
fill="currentColor"     ← EXCEPTION: solid dots, moon icon, palette dots
```

Color is controlled entirely by the parent container's CSS `color` property:

```tsx
// Active icon — accent color
<button style={{ color: "var(--app-accent-500)" }}>
  <svg ... dangerouslySetInnerHTML={{ __html: navIconSvg[icon] }} />
</button>

// Inactive icon — zinc via Tailwind
<button className="text-zinc-400 dark:text-zinc-600">
  <svg ... dangerouslySetInnerHTML={{ __html: navIconSvg[icon] }} />
</button>
```

### Depth via Opacity Layering

This is the signature visual style. Every icon has two layers:

```
┌──────────────────────────────┐
│  Background shape            │  opacity="0.5"  (de-emphasized)
│  ┌──────────────────────┐    │
│  │  Foreground detail   │    │  opacity="1.0"  (default, no attr needed)
│  └──────────────────────┘    │
└──────────────────────────────┘
```

**Pattern**: The larger container/body shape uses `opacity="0.5"`, while the smaller foreground glyph (checkmark, clock hands, vertical line, etc.) renders at full opacity.

### Line Caps & Joins

```
stroke-linecap="round"       ← always for path endpoints
stroke-linejoin="round"      ← always for multi-segment paths
```

### No Fills Rule

Icons are outline-only. **Exceptions** (solid fills):
- Sun icon center: `<circle fill="currentColor" />`
- Moon icon body: `<path fill="currentColor" />`
- Palette dots: `<circle fill="currentColor" />`

---

## Icon Registry (Complete)

### Navigation Icons (`navIconSvg`)

Used in sidebar rail, header tabs, and secondary panel.

#### `dashboard` — House with vertical line

```html
<!-- Body: house shape (0.5 opacity) -->
<path opacity="0.5" d="M2 12.2C2 9.92 2 8.77 2.52 7.82C3.04 6.87 3.99 6.29 5.88 5.11L7.88 3.87C9.89 2.62 10.89 2 12 2C13.11 2 14.11 2.62 16.12 3.87L18.12 5.11C20.01 6.29 20.96 6.87 21.48 7.82C22 8.77 22 9.92 22 12.2V13.73C22 17.63 22 19.58 20.83 20.79C19.66 22 17.77 22 14 22H10C6.23 22 4.34 22 3.17 20.79C2 19.58 2 17.63 2 13.73V12.2Z"
  stroke="currentColor" stroke-width="1.8"/>

<!-- Detail: center vertical line -->
<path d="M12 15V18" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"/>
```

#### `profile` — Person avatar

```html
<!-- Detail: head circle (full opacity) -->
<circle cx="12" cy="6" r="4" stroke="currentColor" stroke-width="1.8"/>

<!-- Body: torso arc (0.5 opacity) -->
<path opacity="0.5" d="M20 17.5C20 19.99 20 22 12 22C4 22 4 19.99 4 17.5C4 15.01 7.58 13 12 13C16.42 13 20 15.01 20 17.5Z"
  stroke="currentColor" stroke-width="1.8"/>
```

#### `shield` — Shield with checkmark

```html
<!-- Body: shield outline (0.5 opacity) -->
<path opacity="0.5" d="M3 10.42V8.24C3 5.54 3 4.19 3.87 3.38C4.74 2.58 6.03 2.48 8.6 2.28L9.4 2.21C10.56 2.12 11.14 2.05 11.72 2.02C11.9 2.01 12.1 2.01 12.28 2.02C12.86 2.05 13.44 2.12 14.6 2.21L15.4 2.28C17.97 2.48 19.26 2.58 20.13 3.38C21 4.19 21 5.54 21 8.24V10.42C21 14.74 21 16.91 19.85 18.56C18.69 20.21 15.81 21.42 12.88 21.95C12.32 22.05 11.68 22.05 11.12 21.95C8.19 21.42 5.31 20.21 4.15 18.56C3 16.91 3 14.74 3 10.42Z"
  stroke="currentColor" stroke-width="1.8"/>

<!-- Detail: checkmark -->
<path d="M9.5 12.5L11 14L14.5 10.5"
  stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>
```

#### `sessions` — Monitor with clock

```html
<!-- Body: rounded rectangle (0.5 opacity) -->
<path opacity="0.5" d="M2 12C2 8.23 2 6.34 3.17 5.17C4.34 4 6.23 4 10 4H14C17.77 4 19.66 4 20.83 5.17C22 6.34 22 8.23 22 12C22 15.77 22 17.66 20.83 18.83C19.66 20 17.77 20 14 20H10C6.23 20 4.34 20 3.17 18.83C2 17.66 2 15.77 2 12Z"
  stroke="currentColor" stroke-width="1.8"/>

<!-- Detail: clock hands -->
<path d="M12 8V12L14.5 14.5"
  stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>
```

#### `admin` — Shield with exclamation

```html
<!-- Body: shield (same path as shield, 0.5 opacity) -->
<path opacity="0.5" d="M3 10.42V8.24C3 5.54 ..."
  stroke="currentColor" stroke-width="1.8"/>

<!-- Detail: exclamation mark (stroke-width="2" for emphasis) -->
<path d="M12 8V12M12 16H12.01"
  stroke="currentColor" stroke-width="2" stroke-linecap="round"/>
```

#### `settings` — Gear cog

```html
<!-- Detail: center circle (full opacity) -->
<circle cx="12" cy="12" r="3" stroke="currentColor" stroke-width="1.8"/>

<!-- Body: gear teeth (0.5 opacity — note: opacity on the path, not via attr) -->
<path d="M12.22 2h-.44a2 2 0 00-2 2v.18a2 2 0 01-1 1.73l-.43.25a2 2 0 01-2 0l-.15-.08a2 2 0 00-2.73.73l-.22.38a2 2 0 00.73 2.73l.15.1a2 2 0 011 1.72v.51a2 2 0 01-1 1.74l-.15.09a2 2 0 00-.73 2.73l.22.38a2 2 0 002.73.73l.15-.08a2 2 0 012 0l.43.25a2 2 0 011 1.73V20a2 2 0 002 2h.44a2 2 0 002-2v-.18a2 2 0 011-1.73l.43-.25a2 2 0 012 0l.15.08a2 2 0 002.73-.73l.22-.39a2 2 0 00-.73-2.73l-.15-.08a2 2 0 01-1-1.74v-.5a2 2 0 011-1.74l.15-.09a2 2 0 00.73-2.73l-.22-.38a2 2 0 00-2.73-.73l-.15.08a2 2 0 01-2 0l-.43-.25a2 2 0 01-1-1.73V4a2 2 0 00-2-2z"
  stroke="currentColor" stroke-width="1.8" opacity="0.5"/>
```

#### `logout` — Door with arrow

```html
<!-- Body: door panel (0.5 opacity) -->
<path opacity="0.5" d="M15 2H14C11.17 2 9.76 2 8.88 2.88C8 3.76 8 5.17 8 8V16C8 18.83 8 20.24 8.88 21.12C9.76 22 11.17 22 14 22H15C17.83 22 19.24 22 20.12 21.12C21 20.24 21 18.83 21 16V8C21 5.17 21 3.76 20.12 2.88C19.24 2 17.83 2 15 2Z"
  stroke="currentColor" stroke-width="2"/>

<!-- Detail: exit arrow -->
<path d="M8 12H2M2 12L5.5 9M2 12L5.5 15"
  stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>
```

#### `company` — Storefront

```html
<!-- Body: awning + baseline (0.5 opacity) -->
<path opacity="0.5" d="M3 21h18M3 7v1a3 3 0 0 0 6 0V7m0 1a3 3 0 0 0 6 0V7m0 1a3 3 0 0 0 6 0V7H3l2-4h14l2 4"
  stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>

<!-- Detail: support pillars -->
<path d="M5 21V10.85M19 21V10.85"
  stroke="currentColor" stroke-width="1.8" stroke-linecap="round"/>
```

#### `page` — Document with lines (header-only)

```html
<!-- Body: document rectangle (0.5 opacity) -->
<path opacity="0.5" d="M3 10C3 6.23 3 4.34 4.17 3.17C5.34 2 7.23 2 11 2H13C16.77 2 18.66 2 19.83 3.17C21 4.34 21 6.23 21 10V14C21 17.77 21 19.66 19.83 20.83C18.66 22 16.77 22 13 22H11C7.23 22 5.34 22 4.17 20.83C3 19.66 3 17.77 3 14V10Z"
  stroke="currentColor" stroke-width="1.8"/>

<!-- Detail: text lines -->
<path d="M8 12H16" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"/>
<path d="M8 8H16" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"/>
<path d="M8 16H13" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"/>
```

### Appearance Panel Tab Icons (`PANEL_TAB_SVGS`)

#### `theme` — Sun rays

```html
<circle cx="12" cy="12" r="3" stroke="currentColor" stroke-width="2"/>
<path d="M12 2v3M12 19v3M4.22 4.22l2.12 2.12M17.66 17.66l2.12 2.12M2 12h3M19 12h3M4.22 19.78l2.12-2.12M17.66 6.34l2.12-2.12"
  stroke="currentColor" stroke-width="1.5" stroke-linecap="round" opacity="0.5"/>
```

#### `layout` — Grid squares

```html
<rect x="3" y="3" width="7" height="7" rx="1.5" stroke="currentColor" stroke-width="2" fill="none"/>
<rect x="14" y="3" width="7" height="7" rx="1.5" stroke="currentColor" stroke-width="2" fill="none" opacity="0.5"/>
<rect x="14" y="14" width="7" height="7" rx="1.5" stroke="currentColor" stroke-width="2" fill="none"/>
<rect x="3" y="14" width="7" height="7" rx="1.5" stroke="currentColor" stroke-width="2" fill="none" opacity="0.5"/>
```

#### `typography` — Letter T

```html
<path d="M4 7V4h16v3" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>
<path d="M9 20h6" stroke="currentColor" stroke-width="2" stroke-linecap="round" opacity="0.5"/>
<path d="M12 4v16" stroke="currentColor" stroke-width="2" stroke-linecap="round"/>
```

### Special Sidebar Icons

#### Sun (light mode toggle)

```html
<circle cx="12" cy="12" r="4.5" fill="currentColor"/>
<path d="M12 2v2M12 20v2M4.22 4.22l1.42 1.42M18.36 18.36l1.42 1.42M2 12h2M20 12h2M4.22 19.78l1.42-1.42M18.36 5.64l1.42-1.42"
  stroke="currentColor" stroke-width="1.8" stroke-linecap="round"/>
```

Note: Sun center uses `fill="currentColor"` — this is a solid-fill exception.

#### Moon (dark mode toggle)

```html
<path d="M12 22C17.52 22 22 17.52 22 12C22 11.54 21.31 11.46 21.07 11.86C19.93 13.74 17.86 15 15.5 15C11.91 15 9 12.09 9 8.5C9 6.14 10.26 4.07 12.14 2.93C12.54 2.69 12.46 2 12 2C6.48 2 2 6.48 2 12C2 17.52 6.48 22 12 22Z"
  fill="currentColor"/>
```

Note: Entirely `fill="currentColor"` — no stroke.

#### Palette (appearance button)

```html
<path d="M2 12C2 6.48 6.48 2 12 2C17.52 2 22 6.48 22 12C22 12.76 21.39 13.4 20.63 13.4H18.92C18.15 13.4 17.52 14.04 17.52 14.8C17.52 15.13 17.65 15.43 17.86 15.66C18.21 16.05 18.41 16.56 18.41 17.12C18.41 18.37 17.39 19.12 16.14 19.12C14.89 19.12 13.87 18.37 13.87 17.12V16.84C13.87 16.07 13.24 15.44 12.47 15.44C11.7 15.44 11.07 16.07 11.07 16.84C11.07 18.54 9.65 19.95 7.96 19.95C4.62 19.77 2 16.23 2 12Z"
  stroke="currentColor" stroke-width="1.8" opacity="0.5"/>
<circle cx="7.5" cy="11.5" r="1.5" fill="currentColor"/>
<circle cx="11.5" cy="7.5" r="1.5" fill="currentColor"/>
<circle cx="16.5" cy="9.5" r="1.5" fill="currentColor"/>
```

Note: Palette body is stroked with 0.5 opacity; color dots use `fill="currentColor"`.

---

## Utility Icons (Ad-hoc, Inline)

Small utility icons are defined inline, not in the registry. They follow a lighter spec:

| Icon | Render Size | Stroke Width | Usage |
| --- | --- | --- | --- |
| Close (×) | 11–14px | 2.5 | Tab close, dialog close |
| Chevron (▾) | 10–14px | 2–2.5 | Dropdowns, accordions |
| Plus (+) | 12px | 2 | Add actions |
| Minus (−) | 12px | 2.5 | Stepper decrease |
| Search (🔍) | 14px | 2 | Search field prefix |
| Copy (📋) | 13px | 2 | Action buttons |
| Import (⬇) | 13px | 2 | Action buttons |
| Reset (↻) | 13px | 2 | Action buttons |
| Checkmark (✓) | 11px | 3 | Color selection overlay |

### Inline Pattern

```tsx
<svg width="14" height="14" viewBox="0 0 24 24" fill="none"
  stroke="currentColor" strokeWidth="2.5" strokeLinecap="round">
  <path d="M18 6L6 18M6 6l12 12" />
</svg>
```

---

## Rendering Sizes

| Context | `width` × `height` | Usage |
| --- | --- | --- |
| 22 × 22 | Sidebar primary rail, secondary panel items |
| 16 × 16 | Theme toggle (sun/moon), palette icon, appearance header |
| 15 × 15 | Header tab bar icons |
| 14 × 14 | Header dropdown items, search icon, tab management |
| 13 × 13 | Appearance panel tab bar, footer action buttons |
| 12 × 12 | Stepper buttons, custom color expand chevron |
| 11 × 11 | Tab close button |

---

## Adding a New Navigation Icon

### Step 1: Design the icon

Follow these rules:
1. Design in a 24×24 viewBox
2. Use 2 layers: background shape at `opacity="0.5"`, foreground detail at full opacity
3. All strokes use `stroke="currentColor"` and `stroke-width="1.8"`
4. Use `stroke-linecap="round"` and `stroke-linejoin="round"`
5. No fills (unless it's a solid dot/circle accent)

### Step 2: Add to the registry

```typescript
// In dashboard-sidebar.tsx
const navIconSvg: Record<string, string> = {
  // ... existing ...
  invoice:
    '<path opacity="0.5" d="M4 4C4 2.9 4.9 2 6 2h8l6 6v12c0 1.1-.9 2-2 2H6c-1.1 0-2-.9-2-2V4Z" stroke="currentColor" stroke-width="1.8"/>'
    + '<path d="M8 13h8M8 17h5" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"/>',
}
```

### Step 3: Duplicate to header (if needed for tabs)

The header maintains its own copy of `navIconSvg`. Add the same entry in `dashboard-header.tsx`:

```typescript
// In dashboard-header.tsx
const navIconSvg: Record<string, string> = {
  // ... existing ...
  invoice: '...same paths...',
}
```

### Step 4: Wire to navigation

```typescript
// In useSections():
{ key: "invoices", to: "/invoices", icon: "invoice", label: t("nav.invoices") }
```

### Step 5: Tab mapping

The tab store auto-maps route paths to icon keys. Ensure the key matches the route segment name for auto-detection, or add explicit mapping in `useTabStore`.

---

## Why Raw SVG Instead of HugeIcons?

1. **Opacity layering** — The dual-layer `opacity="0.5"` depth effect is unique to this project. Library icons are single-layer.
2. **Neumorphic compatibility** — `PrimaryIconButton` needs exact control over `boxShadow`, `background`, and `border` per shadow mode. Raw SVGs avoid wrapper nesting.
3. **Bundle size** — 8 icon paths (~3KB) vs importing `@hugeicons/core-free-icons` (~200KB).
4. **Consistency** — Navigation icons share identical stroke weight and opacity treatment across sidebar, header, and panels.

**HugeIcons** is still used for page content where the full icon library is needed:

```tsx
import { Home01Icon } from "@hugeicons/core-free-icons"
import { HugeiconsIcon } from "@hugeicons/react"

<HugeiconsIcon icon={Home01Icon} className="text-lg" strokeWidth={1.5} />
```
