# gRPC Client (ConnectRPC)

## Architecture

```
Proto files (proto/*.proto)
    │
    ▼  @bufbuild/protoc-gen-es
Generated TS (src/gen/*_pb.ts)
    │
    ▼  createClient()
Typed clients (src/config/grpc.ts)
    │
    ▼  gRPC-Web transport
Backend (localhost:50050)
```

## Transport Setup

```tsx
// config/grpc.ts
import { createClient } from "@connectrpc/connect"
import { createGrpcWebTransport } from "@connectrpc/connect-web"

const transport = createGrpcWebTransport({
  baseUrl: env.apiUrl,  // VITE_API_URL → "http://localhost:50050"
})
```

## Available Clients

```tsx
export const authClient = createClient(AuthService, transport)
export const companyClient = createClient(CompanyService, transport)
export const billingClient = createClient(BillingService, transport)
export const subscriptionClient = createClient(SubscriptionService, transport)
export const businessTypeClient = createClient(BusinessTypeService, transport)
export const couponClient = createClient(CouponService, transport)
export const roleClient = createClient(RoleService, transport)
export const notificationClient = createClient(NotificationService, transport)
export const currencyClient = createClient(CurrencyService, transport)
export const activityClient = createClient(ActivityService, transport)
export const adminClient = createClient(AdminService, transport)
export const healthClient = createClient(HealthService, transport)
```

All clients re-exported from `config/index.ts`.

## Usage Patterns

### Unauthenticated Call

```tsx
import { authClient } from "@/config"

const res = await authClient.login({ identifier: email, password })
```

### Authenticated Call

```tsx
import { companyClient } from "@/config"
import { useAuth } from "@/stores"

const { authHeaders } = useAuth()
const res = await companyClient.listBranches(
  { companyId, page: 1, pageSize: 50 },
  { headers: authHeaders() }
)
```

### Error Handling

```tsx
import { friendlyError } from "@/utils"

try {
  await authClient.login({ identifier, password })
} catch (err) {
  const msg = friendlyError(err, t("auth.loginFailed"))
  // msg = "Invalid credentials" (from ConnectError code mapping)
}
```

The `friendlyError()` function maps gRPC status codes to user messages:
| gRPC Code | Friendly Message |
|---|---|
| `unauthenticated` | Invalid credentials |
| `permission_denied` | Access denied |
| `not_found` | Not found |
| `already_exists` | Already exists |
| `resource_exhausted` | Too many requests |
| `unavailable` | Service unavailable |
| `internal` | Something went wrong |

It also extracts the detail message from `[code] detail` format.

## Proto Codegen

Generated files in `src/gen/` are produced by `@bufbuild/protoc-gen-es`. **Do not edit.**

### Regenerating

```bash
cd web
npx buf generate ../proto
```

Or if using `protoc-gen-es` directly with `buf.gen.yaml`.

## Adding a New Client

1. Generate the proto TS: `npx buf generate ../proto/<module>.proto`
2. Import the service descriptor in `config/grpc.ts`
3. Create and export the client: `export const fooClient = createClient(FooService, transport)`
4. Add re-export in `config/index.ts`

## Environment Variables

```bash
# .env
VITE_API_URL=http://localhost:50050
VITE_GOOGLE_CLIENT_ID=xxx.apps.googleusercontent.com
```
