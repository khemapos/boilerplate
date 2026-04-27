# State Management

All global state uses **Zustand v5** stores. Each store is a `create<T>()` call with actions as closures.

## Stores

| Store | File | Purpose |
|---|---|---|
| `useAuth` | `stores/auth.ts` | User, tokens, login/register/logout, auto-refresh |
| `useAppearanceStore` | `stores/appearance.ts` | 40+ UI settings, CSS var injection to `:root` |
| `useCompanyStore` | `stores/company.ts` | Active company/branch context, branch switching |
| `useSidebarStore` | `stores/sidebar.ts` | Sidebar collapsed state, active section |
| `useTabStore` | `stores/tab.ts` | Browser-style tabs for dashboard pages |

## Store Pattern

```tsx
import { create } from "zustand"

interface MyState {
  value: string
  setValue: (v: string) => void
}

export const useMyStore = create<MyState>((set, get) => ({
  value: "",
  setValue: (v) => set({ value: v }),
}))
```

## `useAuth` — Authentication

### Key Features
- JWT access/refresh token pair stored in `localStorage`
- Auto-refresh timer: schedules `refreshToken` call 60s before expiry
- `userFromProto()` maps proto response to clean `User` type
- Auto-fetches profile on store creation (client-side only)

### API
```tsx
const { user, isLoading, login, register, googleLogin, logout, authHeaders } = useAuth()

// Login
const result = await login(identifier, password)
if (result.requires2FA) { /* handle 2FA */ }

// Auth headers for gRPC calls
const headers = authHeaders()
await someClient.someMethod({}, { headers })

// Logout
await logout()
```

### Token Flow
```
Login → setTokens(access, refresh, expiresIn)
         ├── Store in localStorage
         ├── Update Zustand state
         └── Schedule refresh timer (ttl - 60s)
              └── doRefreshToken(refreshToken) → new token pair
```

## `useAppearanceStore` — UI Theming

### Key Features
- 40+ settings (colors, radius, shadow, font, density, layout, etc.)
- `applyToDOM()` writes 50+ CSS custom properties to `:root`
- Persists to `localStorage` with 300ms debounce
- MutationObserver watches `<html class="dark">` for dark mode changes
- 12 OKLCH color presets with 11-step scales

### API
```tsx
const s = useAppearanceStore((st) => st.settings)
const update = useAppearanceStore((st) => st.update)

update("colorPreset", "violet")
update("radius", "lg")
update("shadow", "neumorphic")
```

## `useCompanyStore` — Multi-Tenant Context

### Key Features
- Active company/branch persisted to `localStorage`
- Fetches context from backend on auth resolve
- Optimistic branch switching
- Computed helpers: `isOwner()`, `isAdmin()`

### API
```tsx
const { context, branches, fetchContext, fetchBranches, switchBranch } = useCompanyStore()

// Fetch on auth resolve
await fetchContext()
await fetchBranches()

// Switch branch (optimistic update + server sync)
await switchBranch(branchId)
```

## `useSidebarStore` — Sidebar State

```tsx
const { collapsed, activeSection, toggle, setActiveSection } = useSidebarStore()
```

## `useTabStore` — Tab Management

Browser-style tabs for multi-page navigation within the dashboard.

```tsx
const { tabs, activeTab, addTab, removeTab, setActiveTab } = useTabStore()
```

## Conventions

1. **Barrel exports** — All stores re-exported from `stores/index.ts`
2. **Typed interfaces** — Full TypeScript types for state and actions
3. **Auth headers helper** — `useAuth().authHeaders()` returns `{ authorization: Bearer ... }`
4. **Client-side only** — `isBrowser` check for localStorage/window access
5. **No SSR** — Pure SPA, all stores initialize on client
