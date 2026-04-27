# Anachak Web Frontend — Agent Rules

## Architecture Rules

1. **File-based routing** — All pages live in `src/routes/`. Never create routing configs manually.
2. **Layout groups** — `_auth/` for unauthenticated pages, `_app/` for authenticated dashboard pages.
3. **Zustand for global state** — No React Context for shared state. Zustand stores only.
4. **ConnectRPC for API** — Use typed clients from `@/config`. Never use fetch/axios for backend calls.
5. **Theme via CSS vars** — Use `var(--surface-card)`, `var(--app-radius-card)`, etc. Never hardcode colors for themed surfaces.
6. **Generated code is read-only** — Never edit `src/gen/*_pb.ts` or `routeTree.gen.ts`.

## Coding Standards

### TypeScript

- **Strict mode** — `tsconfig.json` has strict checks enabled
- **Path aliases** — Always use `@/` prefix: `@/stores`, `@/config`, `@/components/ui/button`
- **No `any`** — Use proper types, especially for gRPC responses
- **Type re-exports** — Define types in `types/`, re-export from `types/index.ts`

### Imports (Ordered)

```tsx
// 1. External deps (barrel from @/)
import { gooeyToast } from "@/components/ui/goey-toaster"
import { authClient, env } from "@/config"
import { useAuth, useI18n } from "@/stores"
import type { LoginMode } from "@/types"
import { friendlyError, waitForGoogle } from "@/utils"

// 2. External packages
import { HugeiconsIcon, type IconSvgElement } from "@hugeicons/react"
import { createFileRoute, Link, useNavigate } from "@tanstack/react-router"
import { useCallback, useEffect, useRef, useState, type FormEvent } from "react"
```

### Component Conventions

- **Function components only** — No class components
- **Component per route file** — Route file exports `Route` const + default function component
- **Local sub-components** — Small helper components defined in the same file (e.g., `AvatarIcon`, `GlassInput`)
- **No barrel components** — Each shadcn/ui component is its own file

### Styling

- **Tailwind CSS v4** — Use utility classes for static styles
- **CSS custom properties** — Use `var(--token)` for theme-reactive values
- **`cn()` helper** — For conditional class merging: `cn("base", condition && "extra")`
- **Inline styles** — Only for dynamic values from stores (e.g., sidebar width, scale)
- **No CSS modules** — Global `styles.css` + Tailwind only

### Icons

```tsx
import { Home01Icon } from "@hugeicons/core-free-icons"
import { HugeiconsIcon } from "@hugeicons/react"

<HugeiconsIcon icon={Home01Icon} className="text-lg" strokeWidth={1.5} />
```

### Auth Headers

Always use `authHeaders()` for authenticated gRPC calls:
```tsx
const { authHeaders } = useAuth()
await companyClient.listBranches({ companyId }, { headers: authHeaders() })
```

### i18n

- Always use `t()` for user-visible text — never hardcode strings
- Add keys to both `en.json` and `km.json`
- Use dot-notation namespaces: `auth.welcomeBack`, `dashboard.title`

### Error Handling

```tsx
try {
  await someClient.someMethod(data, { headers: authHeaders() })
  gooeyToast.success(t("common.saved"))
} catch (err) {
  const msg = friendlyError(err, t("common.error"))
  gooeyToast.error(t("common.failed"), { description: msg })
}
```

## File Organization

- **Pages** → `src/routes/_app/<page>.tsx` or `src/routes/_auth/<page>.tsx`
- **Shared components** → `src/components/<component>.tsx`
- **UI primitives** → `src/components/ui/<component>.tsx` (shadcn)
- **Stores** → `src/stores/<name>.ts`
- **Types** → `src/types/<name>.ts`
- **Utils** → `src/utils/<name>.ts`
- **Hooks** → `src/hooks/<name>.ts`

## Formatting

- **Prettier** — Configured in `.prettierrc`
- **`prettier-plugin-tailwindcss`** — Auto-sorts Tailwind classes
- **No semicolons** — Project uses no-semicolon style (Prettier config)
- **Double quotes** — For JSX attributes and imports

## Dev Server

```bash
cd web
bun run dev        # Starts on :3000
bun run typecheck  # tsc --noEmit
bun run lint       # ESLint
bun run format     # Prettier --write
```
