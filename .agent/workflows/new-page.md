---
description: Add a new dashboard page with routing, i18n, and sidebar navigation
---

# /new-page

Scaffolds a new authenticated dashboard page. Usage: `/new-page <page-name>`

## Steps

### 1. Create Route File

Create `web/src/routes/_app/<page>.tsx`:

```tsx
import { createFileRoute } from "@tanstack/react-router"

export const Route = createFileRoute("/_app/<page>")({
  component: PageName,
})

function PageName() {
  return (
    <div>
      <h1>Page Title</h1>
    </div>
  )
}
```

### 2. Add i18n Keys

Add translation keys to both locale files:

In `web/src/i18n/locales/en.json`:
```json
{ "<page>": { "title": "Page Title", "description": "..." } }
```

In `web/src/i18n/locales/km.json`:
```json
{ "<page>": { "title": "ចំណងជើង", "description": "..." } }
```

### 3. Add Sidebar Navigation

Edit `web/src/components/dashboard-sidebar.tsx`:
- Add new navigation item with icon and route link
- Place in appropriate section group

### 4. Verify

// turbo
Run `bun run typecheck` from `/Users/sino/Documents/GitHub/anachak_rust/web`.

// turbo
Run `bun run dev` from `/Users/sino/Documents/GitHub/anachak_rust/web` in the background to verify the page renders.
