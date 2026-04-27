# Routing & Dashboard Layout

## TanStack Router (File-Based)

Routes are defined as files in `src/routes/`. The Vite plugin auto-generates `routeTree.gen.ts`.

**Source**: `router.tsx`, `routes/`

---

## Route Tree

```
routes/
├── __root.tsx              # Root: <Outlet /> + <GooeyToaster />
├── _auth.tsx               # Layout: auth pages (dark bg, noise grain, centered card)
├── _auth/
│   ├── login.tsx           # /login
│   └── register.tsx        # /register
├── _app.tsx                # Layout: dashboard (sidebar + header + content card)
├── _app/
│   ├── index.tsx           # /          Dashboard home (overview stats)
│   ├── profile.tsx         # /profile   User profile management
│   ├── branches.tsx        # /branches  Company branch management
│   ├── sessions.tsx        # /sessions  Active session management
│   ├── security.tsx        # /security  2FA, password, security settings
│   └── admin.tsx           # /admin     Admin panel (role-gated)
└── onboarding.tsx          # /onboarding Standalone wizard (no layout group)
```

### Naming Conventions

| Pattern | Meaning |
| --- | --- |
| `_prefix` | Layout route — renders `<Outlet />`, adds no URL segment |
| `__root.tsx` | Root layout — required, wraps everything |
| `index.tsx` | Default route for a directory (`/` for `_app/`) |
| Flat file | Leaf route (`profile.tsx` → `/profile`) |

---

## Router Configuration

```typescript
// router.tsx
export function getRouter() {
  return createRouter({
    routeTree,
    scrollRestoration: true,
    defaultPreload: "intent",       // Preload on hover/focus
    defaultPreloadStaleTime: 0,
  })
}

// Type registration for type-safe navigation
declare module "@tanstack/react-router" {
  interface Register {
    router: ReturnType<typeof getRouter>
  }
}
```

---

## Layout Groups

### `__root` — Root Layout

Minimal wrapper. Renders all child routes + global toast notifications.

```tsx
function RootComponent() {
  return (
    <>
      <Outlet />
      <GooeyToaster position="bottom-right" theme="dark" />
    </>
  )
}
```

### `_auth` — Auth Layout

Dark-themed login/register page wrapper.

**Visual**: Dark background (`var(--auth-bg)`) + noise grain SVG overlay + centered 440px card with entry animation.

```
_auth.tsx renders:
├── Dark bg with noise grain overlay (SVG feTurbulence filter)
└── Centered card (max-w-[440px], auth-enter animation)
    └── <Outlet /> — login.tsx or register.tsx
```

### `_app` — Dashboard Layout

Full dashboard with sidebar, tab header, and themed content card.

```
_app.tsx renders:
├── <DashboardSidebar />
└── <main> (fixed positioning, left offset = sidebar width)
    ├── Tab Header (DashboardHeader) — rounded bar, backdrop blur
    ├── Content Card — themed scrollable container
    │   └── <div padding=density-aware> <Outlet /> </div>
    └── Footer (optional, from AppearanceStore)
```

---

## Dashboard Layout Detail (`_app.tsx`)

### Sidebar Width Calculation

```typescript
const collapsedW = s.sidebarCollapsedWidth       // default: 80px
const expandedW = collapsedW + s.sidebarWidth     // default: 80 + 243 = 323px
const isFloating = s.sidebarStyle === "floating"

// Floating mode: secondary panel overlays, don't push main
const sidebarWidth = isFloating
  ? collapsedW
  : activeSection !== null ? expandedW : collapsedW
```

### Content Card Styling

The content card adapts to shadow preset:

```typescript
style={{
  backgroundColor: "var(--surface-card)",
  backgroundImage: isNeumorphic ? "var(--surface-card-bg, none)" : "none",
  borderRadius: "min(var(--app-radius-card), 24px)",
  boxShadow: isDreamy
    ? "var(--shadow-dreamy, var(--shadow-card))"
    : "var(--shadow-card)",
  border: (isNeumorphic || isGlass)
    ? "1px solid var(--surface-border)" : "none",
  // Glass mode adds backdrop blur
  ...(isGlass ? { backdropFilter: "blur(24px)" } : {}),
  // Interface scale transforms
  ...(scale !== 1 ? {
    transform: `scale(${scale})`,
    transformOrigin: "top left",
    width: `${100 / scale}%`,
  } : {}),
}}
```

### Density-Aware Padding

```html
<div style={{ padding: "calc(1.5rem * var(--density-space, 1))" }}>
  <Outlet />
</div>
```

---

## Auth Guard Flow

`_app.tsx` implements a three-stage guard:

```
1. Auth check     → No user? → redirect /login
2. Context hydrate → Fetch company context + branches
3. Onboarding check → No company? → redirect /onboarding
```

```typescript
// Stage 1: Auth
useEffect(() => {
  if (!isLoading && !user) navigate({ to: "/login" })
}, [isLoading, user])

// Stage 2: Hydrate company context
useEffect(() => {
  if (user && !isContextLoaded) {
    fetchContext().then((ctx) => {
      if (ctx) fetchBranches()
    })
  }
}, [user, isContextLoaded])

// Stage 3: Onboarding redirect
useEffect(() => {
  if (user && isContextLoaded && !hasCompany) navigate({ to: "/onboarding" })
}, [user, isContextLoaded, hasCompany])
```

**Loading state**: Shows centered `<Spinner />` while `isLoading || !user`.

---

## Sidebar Navigation Structure

The sidebar uses a `useSections()` hook returning `NavSection[]`:

```typescript
interface NavSection {
  id: string           // "main" | "company" | "admin"
  title: string        // i18n label
  icon: string         // navIconSvg key
  groups: NavGroup[]   // grouped nav items
}

interface NavGroup {
  label: string
  items: NavItem[]
}

interface NavItem {
  key: string          // unique identifier
  to: string           // route path
  icon: string         // navIconSvg key
  label: string        // i18n label
  adminOnly?: boolean  // role-gated
}
```

### Current Sections

| Section ID | Icon | Groups → Items |
| --- | --- | --- |
| `main` | `dashboard` | **Overview**: overview (`/`) · **Account**: profile (`/profile`), security (`/security`), sessions (`/sessions`) |
| `company` | `company` | **Management**: branches (`/branches`) |
| `admin` | `admin` | **Management**: admin (`/admin`, adminOnly) |

### Primary Rail → Secondary Panel

The sidebar has two layers:
1. **Primary rail** (72px) — section icons (top) + theme/lang/logout (bottom)
2. **Secondary panel** (sidebarWidth) — slides out with grouped nav items for the active section

---

## Dashboard Page Pattern

All dashboard pages use the `.db` CSS utility classes:

### CSS Classes (from `styles.css`)

```css
.db {
  min-height: 100%;
  padding-bottom: 40px;
  animation: page-fade-in 0.35s cubic-bezier(0.25, 1, 0.5, 1) both;
}

.db-inner {
  margin: 0 auto;
  padding: 0 32px;
}

.db-header {
  display: flex;
  align-items: flex-end;
  justify-content: space-between;
  padding: 28px 0 12px;
  gap: 16px;
  flex-wrap: wrap;
}

.db-title {
  font-size: 1.5rem;
  font-weight: 700;
  letter-spacing: -0.03em;
  color: var(--text-primary);
}

.db-accent { color: var(--app-accent-500); }
.db-sub { font-size: 0.82rem; color: var(--text-secondary); }

/* Responsive */
@media (max-width: 768px) {
  .db-inner { padding: 0 16px; }
  .db-header { padding: 20px 0 10px; }
}
```

### Page Template

```tsx
import { createFileRoute } from "@tanstack/react-router"
import { useI18n } from "@/stores"

export const Route = createFileRoute("/_app/mypage")({
  component: MyPage,
})

function MyPage() {
  const t = useI18n((s) => s.t)

  return (
    <div className="db">
      <div className="db-inner">
        {/* Header */}
        <header className="db-header">
          <div>
            <h1 className="db-title">{t("mypage.title")}</h1>
            <p className="db-sub">{t("mypage.subtitle")}</p>
          </div>
        </header>

        {/* Content cards */}
        <div
          className="overflow-hidden border"
          style={{
            borderRadius: "var(--app-radius-card, 16px)",
            background: "var(--surface-card)",
            borderColor: "var(--surface-border)",
            boxShadow: "var(--shadow-card)",
          }}
        >
          {/* Card content */}
        </div>
      </div>
    </div>
  )
}
```

### Theme-Aware Card Pattern

Every content card in dashboard pages uses these 4 style properties:

```typescript
style={{
  borderRadius: "var(--app-radius-card, 16px)",
  background: "var(--surface-card)",
  borderColor: "var(--surface-border)",
  boxShadow: "var(--shadow-card)",
}}
```

### Section Header Pattern

Cards with titled sections use this border pattern:

```tsx
<div style={{ borderBottom: "1px solid var(--surface-border)" }}>
  <div className="flex items-center gap-3">
    <div
      className="flex h-8 w-8 items-center justify-center rounded-lg"
      style={{ background: "color-mix(in oklch, var(--app-accent-500) 12%, transparent)" }}
    >
      {/* icon */}
    </div>
    <h2 style={{ color: "var(--text-primary)" }}>{title}</h2>
  </div>
</div>
```

---

## Route Definition Pattern

```tsx
import { createFileRoute } from "@tanstack/react-router"

export const Route = createFileRoute("/_app/profile")({
  component: ProfilePage,
})

function ProfilePage() {
  return <div>...</div>
}
```

**Key rules**:
- Route string must match file path: `/_app/profile` for `routes/_app/profile.tsx`
- Component is a named function, not an arrow function
- Export `Route` as a named export (not default)

---

## Adding a New Dashboard Page

1. **Create the route file**: `src/routes/_app/<page>.tsx`
2. **Define the route**: `export const Route = createFileRoute("/_app/<page>")({ component: Page })`
3. **Use dashboard CSS**: Wrap content in `<div className="db"><div className="db-inner">...</div></div>`
4. **Add i18n keys**: Add to `en.json` and `km.json`
5. **Add nav item**: In `dashboard-sidebar.tsx` → `useSections()`, add to appropriate section/group
6. **Add icon**: If needed, add SVG path to `navIconSvg` registry (see [svg-icons.md](./svg-icons.md))
7. **Route tree auto-regenerates** on save (Vite plugin)

### Sidebar Wiring Example

```typescript
// In useSections(), add to an existing group:
{
  key: "invoices",
  to: "/invoices",
  icon: "invoice",       // must exist in navIconSvg
  label: t("nav.invoices"),
}
```

### Tab Store Integration

The `DashboardHeader` tab bar automatically picks up new routes via `useTabStore.addTab(pathname)`. The tab icon is resolved from `navIconSvg[tab.icon]`, falling back to the `page` icon if not found.

---

## Navigation Patterns

### Programmatic Navigation

```tsx
import { useNavigate } from "@tanstack/react-router"

const navigate = useNavigate()
navigate({ to: "/profile" })
```

### Link Component

```tsx
import { Link } from "@tanstack/react-router"

<Link to="/profile" className="...">Profile</Link>
```

### Active Route Detection

```tsx
import { useLocation } from "@tanstack/react-router"

const location = useLocation()
const isActive = location.pathname === "/profile"
```
