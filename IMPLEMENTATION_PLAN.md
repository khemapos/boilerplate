# Rust gRPC Microservice Boilerplate - Implementation Plan

## Project Status
- **Current Completion**: 9% (1 of 11 services implemented)
- **Estimated Total Effort**: 26-39 developer days
- **Target**: Production-ready multi-tenant SaaS platform

---

## Phase 1: Proto Definitions & Database Schema (3-4 days)

### 1.1 Proto File Creation (2 days)

Create proto files following the [`auth.proto`](proto/auth.proto:1) pattern:

#### High Priority Services
- **`proto/company.proto`** (18 RPCs)
  - Company CRUD operations
  - Branch management
  - Member management with role assignment
  - Company settings and preferences

- **`proto/billing.proto`** (7 RPCs)
  - Payment creation and processing
  - KHQR generation for Bakong payments
  - Payment status polling
  - Transaction history

- **`proto/subscription.proto`** (4 RPCs)
  - Subscription lifecycle (trial → active → grace → expired)
  - Plan management
  - Usage tracking

#### Medium Priority Services
- **`proto/notification.proto`** (5 RPCs)
  - Notification CRUD
  - gRPC streaming for real-time updates
  - Mark as read/unread

- **`proto/coupon.proto`** (7 RPCs)
  - Coupon creation and validation
  - Redemption tracking
  - Usage limits

- **`proto/role.proto`** (5 RPCs)
  - Role templates with permission sets
  - Custom role creation
  - Permission management

#### Supporting Services
- **`proto/currency.proto`** (3 RPCs)
  - Multi-currency support (USD, KHR, VND, CNY, THB)
  - Exchange rate management

- **`proto/business_type.proto`** (5 RPCs)
  - Business type CRUD
  - Industry categorization

- **`proto/activity.proto`** (1 RPC)
  - Activity logging and retrieval

- **`proto/admin.proto`** (9 RPCs)
  - System-wide admin controls
  - User management
  - Analytics and reporting

#### Proto Standards
```protobuf
syntax = "proto3";

package company.v1;

import "buf/validate/validate.proto";
import "google/protobuf/timestamp.proto";
import "google/protobuf/empty.proto";

option go_package = "github.com/yourusername/yourproject/gen/go/company/v1;companyv1";

service CompanyService {
  rpc CreateCompany(CreateCompanyRequest) returns (CreateCompanyResponse);
  // ... other RPCs
}

message CreateCompanyRequest {
  string name = 1 [(buf.validate.field).string.min_len = 1];
  string business_type_id = 2 [(buf.validate.field).string.uuid = true];
  // ... other fields
}
```

### 1.2 Build Configuration (0.5 days)

**Update [`buf.yaml`](buf.yaml:1)**:
```yaml
version: v2
modules:
  - path: proto
lint:
  use:
    - STANDARD
breaking:
  use:
    - FILE
```

**Run code generation**:
```bash
buf generate
```

**Update [`Cargo.toml`](Cargo.toml:1)** dependencies if needed for new proto features.

### 1.3 Database Migrations (1.5 days)

#### Migration 002: Company & Billing Tables
**File**: `migrations/002_company_billing.sql`

```sql
-- Companies table
CREATE TABLE companies (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    name VARCHAR(255) NOT NULL,
    business_type_id UUID NOT NULL,
    subscription_id UUID,
    owner_id UUID NOT NULL REFERENCES users(id),
    settings JSONB DEFAULT '{}',
    created_at TIMESTAMPTZ DEFAULT NOW(),
    updated_at TIMESTAMPTZ DEFAULT NOW(),
    deleted_at TIMESTAMPTZ
);

-- Branches table
CREATE TABLE branches (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    company_id UUID NOT NULL REFERENCES companies(id) ON DELETE CASCADE,
    name VARCHAR(255) NOT NULL,
    address TEXT,
    phone VARCHAR(50),
    is_main BOOLEAN DEFAULT false,
    created_at TIMESTAMPTZ DEFAULT NOW(),
    updated_at TIMESTAMPTZ DEFAULT NOW()
);

-- Company members table
CREATE TABLE company_members (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    company_id UUID NOT NULL REFERENCES companies(id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    role_id UUID NOT NULL,
    branch_id UUID REFERENCES branches(id),
    joined_at TIMESTAMPTZ DEFAULT NOW(),
    UNIQUE(company_id, user_id)
);

-- Payments table
CREATE TABLE payments (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    company_id UUID NOT NULL REFERENCES companies(id),
    amount DECIMAL(15,2) NOT NULL,
    currency VARCHAR(3) NOT NULL,
    status VARCHAR(50) NOT NULL,
    payment_method VARCHAR(50),
    khqr_data TEXT,
    bakong_transaction_id VARCHAR(255),
    metadata JSONB DEFAULT '{}',
    created_at TIMESTAMPTZ DEFAULT NOW(),
    updated_at TIMESTAMPTZ DEFAULT NOW()
);

-- Indexes
CREATE INDEX idx_companies_owner ON companies(owner_id);
CREATE INDEX idx_branches_company ON branches(company_id);
CREATE INDEX idx_members_company ON company_members(company_id);
CREATE INDEX idx_members_user ON company_members(user_id);
CREATE INDEX idx_payments_company ON payments(company_id);
CREATE INDEX idx_payments_status ON payments(status);
```

#### Migration 003: Subscription Tables
**File**: `migrations/003_subscriptions.sql`

```sql
-- Subscription plans table
CREATE TABLE subscription_plans (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    name VARCHAR(255) NOT NULL,
    description TEXT,
    price DECIMAL(10,2) NOT NULL,
    currency VARCHAR(3) NOT NULL,
    billing_cycle VARCHAR(20) NOT NULL, -- monthly, yearly
    features JSONB DEFAULT '[]',
    max_users INT,
    max_branches INT,
    is_active BOOLEAN DEFAULT true,
    created_at TIMESTAMPTZ DEFAULT NOW()
);

-- Subscriptions table
CREATE TABLE subscriptions (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    company_id UUID NOT NULL REFERENCES companies(id) ON DELETE CASCADE,
    plan_id UUID NOT NULL REFERENCES subscription_plans(id),
    status VARCHAR(50) NOT NULL, -- trial, active, grace_period, expired, cancelled
    trial_ends_at TIMESTAMPTZ,
    current_period_start TIMESTAMPTZ NOT NULL,
    current_period_end TIMESTAMPTZ NOT NULL,
    cancelled_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ DEFAULT NOW(),
    updated_at TIMESTAMPTZ DEFAULT NOW()
);

-- Subscription usage tracking
CREATE TABLE subscription_usage (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    subscription_id UUID NOT NULL REFERENCES subscriptions(id) ON DELETE CASCADE,
    metric VARCHAR(100) NOT NULL,
    value INT NOT NULL,
    recorded_at TIMESTAMPTZ DEFAULT NOW()
);

-- Indexes
CREATE INDEX idx_subscriptions_company ON subscriptions(company_id);
CREATE INDEX idx_subscriptions_status ON subscriptions(status);
CREATE INDEX idx_usage_subscription ON subscription_usage(subscription_id);
```

#### Migration 004: Supporting Services Tables
**File**: `migrations/004_supporting_services.sql`

```sql
-- Roles table
CREATE TABLE roles (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    company_id UUID REFERENCES companies(id) ON DELETE CASCADE,
    name VARCHAR(100) NOT NULL,
    permissions JSONB DEFAULT '[]',
    is_system_role BOOLEAN DEFAULT false,
    created_at TIMESTAMPTZ DEFAULT NOW()
);

-- Coupons table
CREATE TABLE coupons (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    code VARCHAR(50) UNIQUE NOT NULL,
    discount_type VARCHAR(20) NOT NULL, -- percentage, fixed
    discount_value DECIMAL(10,2) NOT NULL,
    max_uses INT,
    current_uses INT DEFAULT 0,
    valid_from TIMESTAMPTZ NOT NULL,
    valid_until TIMESTAMPTZ NOT NULL,
    is_active BOOLEAN DEFAULT true,
    created_at TIMESTAMPTZ DEFAULT NOW()
);

-- Currencies table
CREATE TABLE currencies (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    code VARCHAR(3) UNIQUE NOT NULL,
    name VARCHAR(100) NOT NULL,
    symbol VARCHAR(10),
    exchange_rate DECIMAL(15,6) NOT NULL,
    is_active BOOLEAN DEFAULT true,
    updated_at TIMESTAMPTZ DEFAULT NOW()
);

-- Business types table
CREATE TABLE business_types (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    name VARCHAR(100) NOT NULL,
    description TEXT,
    icon VARCHAR(50),
    is_active BOOLEAN DEFAULT true,
    created_at TIMESTAMPTZ DEFAULT NOW()
);

-- Notifications table
CREATE TABLE notifications (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    company_id UUID REFERENCES companies(id) ON DELETE CASCADE,
    type VARCHAR(50) NOT NULL,
    title VARCHAR(255) NOT NULL,
    message TEXT NOT NULL,
    data JSONB DEFAULT '{}',
    is_read BOOLEAN DEFAULT false,
    created_at TIMESTAMPTZ DEFAULT NOW()
);

-- Activities table
CREATE TABLE activities (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    company_id UUID REFERENCES companies(id) ON DELETE CASCADE,
    user_id UUID REFERENCES users(id) ON DELETE SET NULL,
    action VARCHAR(100) NOT NULL,
    entity_type VARCHAR(50),
    entity_id UUID,
    metadata JSONB DEFAULT '{}',
    ip_address INET,
    user_agent TEXT,
    created_at TIMESTAMPTZ DEFAULT NOW()
);

-- Indexes
CREATE INDEX idx_roles_company ON roles(company_id);
CREATE INDEX idx_coupons_code ON coupons(code);
CREATE INDEX idx_notifications_user ON notifications(user_id);
CREATE INDEX idx_notifications_company ON notifications(company_id);
CREATE INDEX idx_activities_company ON activities(company_id);
CREATE INDEX idx_activities_user ON activities(user_id);
CREATE INDEX idx_activities_created ON activities(created_at);
```

---

## Phase 2: CompanyService Implementation (2-3 days)

### 2.1 Module Structure Setup (0.5 days)

Create directory structure:
```
internal/modules/company/
├── mod.rs
├── company.rs          # Domain models
├── company_repo.rs     # Database operations
└── company_service.rs  # gRPC service implementation
```

### 2.2 Repository Layer (1 day)

**File**: `internal/modules/company/company_repo.rs`

Implement database operations:
- `create_company()` - Insert company with transaction
- `get_company()` - Fetch by ID with joins
- `update_company()` - Update with optimistic locking
- `delete_company()` - Soft delete
- `list_companies()` - Paginated list with filters
- `add_member()` - Add user to company
- `remove_member()` - Remove user from company
- `update_member_role()` - Change member role
- `create_branch()` - Add branch to company
- `list_branches()` - Get company branches

**Key patterns to follow**:
- Use sqlx transactions for multi-table operations
- Implement soft deletes with `deleted_at` column
- Add proper error handling with custom error types
- Use prepared statements for security

### 2.3 Service Implementation (1 day)

**File**: `internal/modules/company/company_service.rs`

Implement all 18 RPCs:
```rust
#[tonic::async_trait]
impl CompanyService for CompanyServiceImpl {
    async fn create_company(
        &self,
        request: Request<CreateCompanyRequest>,
    ) -> Result<Response<CreateCompanyResponse>, Status> {
        // 1. Extract JWT claims from request metadata
        // 2. Validate request using buf validate
        // 3. Check user permissions
        // 4. Call repository layer
        // 5. Emit CompanyCreated event
        // 6. Return response
    }
    
    // ... implement remaining 17 RPCs
}
```

**Integration points**:
- Extract user context from JWT in request metadata
- Validate subscription status before operations
- Emit events to event bus for audit trail
- Use cache for frequently accessed data
- Implement proper error mapping to gRPC Status codes

### 2.4 Module Registration (0.5 days)

**Update [`internal/modules/mod.rs`](internal/modules/mod.rs:1)**:
```rust
pub mod auth;
pub mod company;
```

**Update [`internal/startup/proto.rs`](internal/startup/proto.rs:1)**:
```rust
pub mod auth {
    tonic::include_proto!("auth");
}
pub mod company {
    tonic::include_proto!("company");
}
```

**Update [`internal/startup/mod.rs`](internal/startup/mod.rs:1)**:
```rust
use crate::internal::modules::company::CompanyServiceImpl;

// In server builder:
.add_service(CompanyServiceServer::new(company_service))
```

### 2.5 Testing (0.5 days)

**Create**: `scripts/company.rb`

Test all 18 RPCs with:
- Valid requests
- Invalid requests (validation errors)
- Permission checks
- Edge cases (duplicate names, invalid IDs)

---

## Phase 3: Billing & Subscription Services (5-6 days)

### 3.1 Bakong Integration (1.5 days)

**File**: `internal/utils/bakong.rs`

Implement Bakong API client:
```rust
pub struct BakongClient {
    api_key: String,
    base_url: String,
    client: reqwest::Client,
}

impl BakongClient {
    pub async fn create_payment(&self, amount: Decimal, currency: &str) -> Result<Payment>;
    pub async fn check_payment_status(&self, transaction_id: &str) -> Result<PaymentStatus>;
    pub async fn generate_khqr(&self, payment: &Payment) -> Result<String>;
}
```

**File**: `internal/utils/khqr.rs`

Implement KHQR generation:
```rust
pub fn generate_khqr_code(
    merchant_id: &str,
    amount: Decimal,
    currency: &str,
    reference: &str,
) -> Result<String> {
    // Generate EMV QR code format
    // Return base64 encoded QR image
}
```

### 3.2 BillingService Implementation (1.5 days)

**Structure**:
```
internal/modules/billing/
├── mod.rs
├── billing.rs
├── billing_repo.rs
└── billing_service.rs
```

**Key RPCs**:
- `CreatePayment` - Initialize payment with KHQR
- `GetPayment` - Fetch payment details
- `ListPayments` - Company payment history
- `ProcessPayment` - Handle payment callback
- `RefundPayment` - Process refunds
- `GetPaymentMethods` - Available payment options
- `UpdatePaymentStatus` - Manual status update

**Integration**:
- Call Bakong API for payment processing
- Generate KHQR codes for display
- Emit payment events for subscription updates
- Store transaction metadata for audit

### 3.3 SubscriptionService Implementation (1.5 days)

**Structure**:
```
internal/modules/subscription/
├── mod.rs
├── subscription.rs
├── subscription_repo.rs
└── subscription_service.rs
```

**Key RPCs**:
- `CreateSubscription` - Start new subscription
- `GetSubscription` - Fetch subscription details
- `UpdateSubscription` - Change plan or status
- `CancelSubscription` - Cancel subscription

**Subscription Lifecycle**:
```
trial → active → grace_period → expired
                ↓
            cancelled
```

**Business Logic**:
- Trial period: 14 days free
- Grace period: 7 days after payment failure
- Auto-renewal on payment success
- Downgrade restrictions based on usage

### 3.4 Subscription Guard Interceptor (1 day)

**File**: `internal/interceptors/subscription_guard.rs`

```rust
pub struct SubscriptionGuard {
    subscription_checker: Arc<SubscriptionChecker>,
}

impl Interceptor for SubscriptionGuard {
    fn call(&mut self, request: Request<()>) -> Result<Request<()>, Status> {
        // 1. Extract company_id from JWT claims
        // 2. Check subscription status
        // 3. Verify feature access based on plan
        // 4. Allow/deny request
    }
}
```

**File**: `internal/interceptors/subscription_checker.rs`

```rust
pub struct SubscriptionChecker {
    cache: Arc<dyn CacheTrait>,
    db: PgPool,
}

impl SubscriptionChecker {
    pub async fn check_subscription(&self, company_id: &str) -> Result<SubscriptionStatus>;
    pub async fn check_feature_access(&self, company_id: &str, feature: &str) -> Result<bool>;
}
```

**Integration**:
- Add to middleware stack in [`internal/startup/mod.rs`](internal/startup/mod.rs:1)
- Cache subscription status for 5 minutes
- Exempt certain RPCs (health checks, auth)

### 3.5 Testing (0.5 days)

Create test scripts:
- `scripts/billing.rb` - Test payment flows
- `scripts/subscription.rb` - Test subscription lifecycle

---

## Phase 4: Supporting Services (6-8 days)

### 4.1 CouponService (1 day)

**RPCs**: Create, Get, List, Update, Delete, Validate, Redeem

**Key Features**:
- Percentage or fixed amount discounts
- Usage limits (total and per-user)
- Date range validation
- Automatic expiration

### 4.2 NotificationService (1.5 days)

**RPCs**: Create, Get, List, MarkAsRead, StreamNotifications

**Key Features**:
- gRPC streaming for real-time updates
- WebSocket broadcast integration
- Notification templates
- User preferences for notification types

**Streaming Implementation**:
```rust
async fn stream_notifications(
    &self,
    request: Request<StreamNotificationsRequest>,
) -> Result<Response<Self::StreamNotificationsStream>, Status> {
    let (tx, rx) = mpsc::channel(100);
    
    // Subscribe to notification events
    // Stream to client
    
    Ok(Response::new(ReceiverStream::new(rx)))
}
```

### 4.3 RoleService (1 day)

**RPCs**: Create, Get, List, Update, Delete

**Key Features**:
- System roles (Owner, Admin, Member, Viewer)
- Custom roles per company
- Permission sets (read, write, delete, admin)
- Role templates for common use cases

### 4.4 CurrencyService (0.5 days)

**RPCs**: List, Get, UpdateExchangeRate

**Supported Currencies**:
- USD (US Dollar)
- KHR (Cambodian Riel)
- VND (Vietnamese Dong)
- CNY (Chinese Yuan)
- THB (Thai Baht)

**Exchange Rate Updates**:
- Manual updates via admin
- Optional: Integration with exchange rate API

### 4.5 BusinessTypeService (0.5 days)

**RPCs**: Create, Get, List, Update, Delete

**Common Business Types**:
- Restaurant
- Retail Store
- Service Provider
- E-commerce
- Manufacturing
- Healthcare
- Education

### 4.6 ActivityService (0.5 days)

**RPC**: ListActivities

**Key Features**:
- Automatic logging via event bus
- Filterable by user, company, action type
- Pagination support
- Retention policy (90 days)

### 4.7 AdminService (1.5 days)

**RPCs**: 9 system-wide admin operations

**Key Features**:
- User management (suspend, activate)
- System statistics
- Company management
- Subscription overrides
- Feature flag management
- System health monitoring

### 4.8 Module Registration (0.5 days)

Update all module exports and service registrations in:
- [`internal/modules/mod.rs`](internal/modules/mod.rs:1)
- [`internal/startup/proto.rs`](internal/startup/proto.rs:1)
- [`internal/startup/mod.rs`](internal/startup/mod.rs:1)

### 4.9 Testing (1 day)

Create comprehensive test scripts for all services.

---

## Phase 5: WebSocket Server (1-2 days)

### 5.1 HTTP Server Implementation (1 day)

**Update**: `internal/startup/http_server.rs`

```rust
pub async fn start_http_server(
    addr: SocketAddr,
    broadcaster: Arc<NotificationBroadcaster>,
    jwt_secret: String,
) -> Result<()> {
    let app = Router::new()
        .route("/ws", get(websocket_handler))
        .layer(Extension(broadcaster))
        .layer(Extension(jwt_secret));
    
    axum::Server::bind(&addr)
        .serve(app.into_make_service())
        .await?;
    
    Ok(())
}

async fn websocket_handler(
    ws: WebSocketUpgrade,
    Extension(broadcaster): Extension<Arc<NotificationBroadcaster>>,
    Extension(jwt_secret): Extension<String>,
    Query(params): Query<HashMap<String, String>>,
) -> impl IntoResponse {
    // 1. Extract JWT token from query params
    // 2. Validate token
    // 3. Extract user_id and company_id
    // 4. Upgrade to WebSocket
    // 5. Subscribe to notifications
}
```

### 5.2 Authentication & Scoping (0.5 days)

**JWT Validation**:
- Accept token in query parameter: `?token=<jwt>`
- Validate signature and expiration
- Extract claims for user and company context

**Message Scoping**:
- Filter notifications by company_id
- Filter by user_id for personal notifications
- Support broadcast messages to all company members

### 5.3 Testing (0.5 days)

Test WebSocket connections:
- Connection with valid JWT
- Connection rejection with invalid JWT
- Message delivery to correct recipients
- Reconnection handling

---

## Phase 6: Testing & Quality Assurance (3-4 days)

### 6.1 Unit Tests (1.5 days)

Add Rust unit tests for:
- Business logic in service implementations
- Validation functions
- Utility functions
- Error handling

**Example**:
```rust
#[cfg(test)]
mod tests {
    use super::*;
    
    #[tokio::test]
    async fn test_create_company_success() {
        // Arrange
        let repo = MockCompanyRepo::new();
        let service = CompanyServiceImpl::new(repo);
        
        // Act
        let result = service.create_company(request).await;
        
        // Assert
        assert!(result.is_ok());
    }
}
```

### 6.2 Integration Tests (1 day)

Complete Ruby test scripts for all services:
- `scripts/company.rb`
- `scripts/billing.rb`
- `scripts/subscription.rb`
- `scripts/coupon.rb`
- `scripts/notification.rb`
- `scripts/role.rb`
- `scripts/currency.rb`
- `scripts/business_type.rb`
- `scripts/activity.rb`
- `scripts/admin.rb`

**Verify**: 592+ assertions pass

### 6.3 Property-Based Tests (0.5 days)

Add property-based tests using `proptest`:
```rust
proptest! {
    #[test]
    fn test_coupon_discount_calculation(
        amount in 0.01f64..10000.0,
        discount in 0.01f64..100.0
    ) {
        let result = calculate_discount(amount, discount);
        assert!(result >= 0.0 && result <= amount);
    }
}
```

### 6.4 Load Testing (1 day)

Use `k6` or `ghz` for gRPC load testing:
- Test concurrent requests
- Measure latency percentiles
- Verify rate limiting
- Test circuit breaker behavior

---

## Phase 7: Documentation & Finalization (2-3 days)

### 7.1 API Documentation (1 day)

**Generate proto documentation**:
```bash
protoc --doc_out=./docs --doc_opt=html,index.html proto/*.proto
```

**Create**:
- API reference documentation
- Request/response examples
- Error code reference
- Authentication guide

### 7.2 Architecture Documentation (1 day)

**Create ADRs** (Architecture Decision Records):
- `docs/adr/001-monolithic-vs-microservices.md`
- `docs/adr/002-database-choice.md`
- `docs/adr/003-caching-strategy.md`
- `docs/adr/004-authentication-approach.md`

**System Architecture Diagram**:
```mermaid
graph TB
    Client[gRPC Client]
    Gateway[API Gateway]
    Auth[Auth Service]
    Company[Company Service]
    Billing[Billing Service]
    Sub[Subscription Service]
    DB[(PostgreSQL)]
    Cache[(Redis)]
    
    Client --> Gateway
    Gateway --> Auth
    Gateway --> Company
    Gateway --> Billing
    Gateway --> Sub
    Auth --> DB
    Company --> DB
    Billing --> DB
    Sub --> DB
    Auth --> Cache
    Company --> Cache
```

### 7.3 API Versioning (0.5 days)

**Update proto packages**:
```protobuf
package auth.v1;
package company.v1;
package billing.v1;
// etc.
```

**Benefits**:
- Backward compatibility
- Gradual migration
- Multiple versions in production

### 7.4 Deployment Documentation (0.5 days)

**Create**:
- `docs/deployment/kubernetes.md` - K8s deployment guide
- `docs/deployment/docker.md` - Docker deployment guide
- `docs/deployment/configuration.md` - Environment variables
- `docs/deployment/monitoring.md` - Observability setup

### 7.5 Operational Runbooks (0.5 days)

**Create**:
- `docs/runbooks/troubleshooting.md` - Common issues
- `docs/runbooks/scaling.md` - Scaling guidelines
- `docs/runbooks/backup-restore.md` - Data management
- `docs/runbooks/incident-response.md` - Incident handling

---

## Implementation Timeline

### Week 1-2: Foundation
- Days 1-4: Phase 1 (Proto + Database)
- Days 5-7: Phase 2 (CompanyService)

### Week 3-4: Core Business Logic
- Days 8-13: Phase 3 (Billing + Subscriptions)
- Days 14-15: Phase 4 Start (Coupon + Notification)

### Week 5-6: Supporting Services
- Days 16-21: Phase 4 Complete (All supporting services)
- Days 22-23: Phase 5 (WebSocket)

### Week 7: Quality & Documentation
- Days 24-27: Phase 6 (Testing)
- Days 28-30: Phase 7 (Documentation)

**Total: 30 working days (6 weeks)**

---

## Success Criteria

### Functional Requirements
- ✅ All 11 services implemented with full RPC coverage
- ✅ Database schema supports all features
- ✅ Authentication and authorization working
- ✅ Subscription lifecycle management functional
- ✅ Payment processing with Bakong integration
- ✅ WebSocket real-time notifications
- ✅ Multi-tenancy with company/branch scoping

### Non-Functional Requirements
- ✅ All tests passing (592+ assertions)
- ✅ API documentation generated
- ✅ Deployment guides complete
- ✅ Load testing results acceptable
- ✅ Monitoring and alerting configured
- ✅ Security audit passed

### Production Readiness
- ✅ Docker images built and tested
- ✅ Kubernetes manifests validated
- ✅ CI/CD pipeline functional
- ✅ Backup and restore procedures documented
- ✅ Incident response runbooks created

---

## Risk Mitigation

### Technical Risks
1. **Bakong API Integration Complexity**
   - Mitigation: Start with mock implementation, add real API later
   - Fallback: Support manual payment confirmation

2. **Database Performance at Scale**
   - Mitigation: Add indexes, implement caching, use connection pooling
   - Monitoring: Track query performance with OpenTelemetry

3. **WebSocket Connection Management**
   - Mitigation: Implement reconnection logic, heartbeat mechanism
   - Testing: Load test with 1000+ concurrent connections

### Project Risks
1. **Scope Creep**
   - Mitigation: Stick to defined RPCs, defer nice-to-have features
   - Process: Require approval for any additions

2. **Timeline Delays**
   - Mitigation: Implement services in priority order
   - Fallback: MVP with Auth + Company + Billing only

---

## Next Steps

1. **Review and approve this plan**
2. **Set up development environment**
3. **Create feature branch: `feature/complete-services`**
4. **Start Phase 1: Proto definitions**

Would you like to proceed with implementation?