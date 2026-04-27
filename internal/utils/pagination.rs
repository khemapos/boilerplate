/// Parsed pagination parameters with sensible defaults.
#[derive(Debug, Clone)]
pub struct Pagination {
    pub page: i32,
    pub page_size: i32,
    pub skip: i64,
}

/// Pagination metadata returned in list responses.
#[derive(Debug, Clone)]
pub struct PaginationMeta {
    pub page: i32,
    pub page_size: i32,
    pub total_count: i64,
    pub total_pages: i64,
}

impl Pagination {
    /// Build pagination from raw page/page_size values (e.g. from gRPC request).
    /// Clamps page_size to [1, 100], defaults page to 1.
    pub fn from_proto(page: i32, page_size: i32) -> Self {
        let page = if page < 1 { 1 } else { page };
        let page_size = page_size.clamp(1, 100);
        let skip = (page as i64 - 1) * page_size as i64;

        Self {
            page,
            page_size,
            skip,
        }
    }

    /// Default pagination: page 1, 20 items.
    pub fn default_page() -> Self {
        Self::from_proto(1, 20)
    }

    /// Build metadata for the response.
    pub fn meta(&self, total_count: i64) -> PaginationMeta {
        let total_pages = if total_count == 0 {
            0
        } else {
            (total_count + self.page_size as i64 - 1) / self.page_size as i64
        };

        PaginationMeta {
            page: self.page,
            page_size: self.page_size,
            total_count,
            total_pages,
        }
    }

    /// SQL LIMIT value (page_size as i64).
    pub fn limit(&self) -> i64 {
        self.page_size as i64
    }
}

/// Cursor-based pagination (for infinite scroll / keyset pagination).
#[derive(Debug, Clone)]
pub struct CursorPagination {
    pub cursor: Option<String>,
    pub limit: i64,
}

impl CursorPagination {
    /// Build cursor pagination from proto fields.
    pub fn from_proto(cursor: &str, page_size: i32) -> Self {
        let limit = if page_size <= 0 {
            20
        } else {
            page_size.min(100) as i64
        };

        Self {
            cursor: if cursor.is_empty() {
                None
            } else {
                Some(cursor.to_string())
            },
            limit,
        }
    }

    /// Fetch limit: request one extra row to detect has_more.
    pub fn fetch_limit(&self) -> i64 {
        self.limit + 1
    }
}
