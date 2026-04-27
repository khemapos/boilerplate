# Component Patterns

## Component Library

56 shadcn/ui components in `components/ui/`. These are Radix-based primitives customized for the project.

### Key Components

| Component | File | Notes |
|---|---|---|
| `Button` | `button.tsx` | CVA variants: default, destructive, outline, ghost, link |
| `Dialog` | `dialog.tsx` | Radix Dialog with backdrop blur |
| `Input` | `input.tsx` | Base input with theme-aware styling |
| `Field` | `field.tsx` | Label + input + error message wrapper |
| `Select` | `select.tsx` | Radix Select with custom trigger |
| `Combobox` | `combobox.tsx` | Searchable select (cmdk-based) |
| `Tabs` | `tabs.tsx` | Radix Tabs |
| `Table` | `table.tsx` | Styled table with header/body/row |
| `Sidebar` | `sidebar.tsx` | Full sidebar primitive (21KB) |
| `Sheet` | `sheet.tsx` | Slide-out panel (Vaul-based) |
| `Spinner` | `spinner.tsx` | Loading spinner |
| `Sonner` | `sonner.tsx` | Toast notifications |
| `InputOTP` | `input-otp.tsx` | OTP code input (6-digit) |

## Major Components

### `AppearancePanel` (53KB)

Full-featured UI customization panel covering:
- Color preset grid (12 presets)
- Shadow preset selector (9 modes)
- Radius selector
- Font family selector (Latin + 5 Khmer fonts)
- Density toggle
- Sidebar style
- Animation speed
- Interface scale slider
- Layout toggles (header, footer, tabs, breadcrumb)
- Theme skin selector (9 background images)
- Dark mode toggle with View Transitions

### `DashboardSidebar` (54KB)

Collapsible sidebar with:
- Logo area
- Navigation groups with icons (HugeIcons)
- Floating/flush modes
- Section expansion (secondary panel)
- Branch switcher integration
- User profile footer
- Responsive collapse

### `DashboardHeader` (23KB)

Top bar with:
- Chrome-style tabs
- Breadcrumb navigation
- Search (⌘K command palette)
- User avatar + dropdown
- Notification bell

## Component Conventions

### Imports
```tsx
// shadcn/ui
import { Button } from "@/components/ui/button"
import { Dialog, DialogContent, DialogTrigger } from "@/components/ui/dialog"

// Icons (HugeIcons)
import { Home01Icon, Settings01Icon } from "@hugeicons/core-free-icons"
import { HugeiconsIcon } from "@hugeicons/react"

// Usage
<HugeiconsIcon icon={Home01Icon} className="text-lg" strokeWidth={1.5} />
```

### Styling
```tsx
// cn() — clsx + tailwind-merge
import { cn } from "@/lib/utils"

<div className={cn("base-classes", conditional && "conditional-classes")}>
```

### CSS Custom Properties in Components
```tsx
// Use theme tokens for dynamic styling
<div style={{
  backgroundColor: "var(--surface-card)",
  borderRadius: "var(--app-radius-card)",
  boxShadow: "var(--shadow-card)",
}}>
```

### Toast Notifications
```tsx
import { gooeyToast } from "@/components/ui/goey-toaster"

gooeyToast.success("Saved!", { description: "Changes applied" })
gooeyToast.error("Failed", { description: msg })
```

### Class Variance Authority (CVA)
```tsx
import { cva, type VariantProps } from "class-variance-authority"

const buttonVariants = cva("base-classes", {
  variants: {
    variant: { default: "...", destructive: "...", outline: "..." },
    size: { default: "...", sm: "...", lg: "..." },
  },
  defaultVariants: { variant: "default", size: "default" },
})
```
