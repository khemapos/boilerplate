use tonic::Status;

/// Validation builder that collects errors and returns them as a single `InvalidArgument` status.
///
/// ```ignore
/// Validator::new()
///     .required("email", &req.email)
///     .email("email", &req.email)
///     .required("password", &req.password)
///     .password("password", &req.password)
///     .check()?;
/// ```
pub struct Validator {
    errors: Vec<String>,
}

#[allow(dead_code)]
impl Validator {
    pub fn new() -> Self {
        Self { errors: Vec::new() }
    }

    /// Field must not be empty.
    pub fn required(&mut self, field: &str, value: &str) -> &mut Self {
        if value.trim().is_empty() {
            self.errors.push(format!("{field} is required"));
        }
        self
    }

    /// Field length must be at most `max` characters.
    pub fn max_len(&mut self, field: &str, value: &str, max: usize) -> &mut Self {
        if value.len() > max {
            self.errors
                .push(format!("{field} must be at most {max} characters"));
        }
        self
    }

    /// Field length must be at least `min` characters (only checked if non-empty).
    pub fn min_len(&mut self, field: &str, value: &str, min: usize) -> &mut Self {
        if !value.is_empty() && value.len() < min {
            self.errors
                .push(format!("{field} must be at least {min} characters"));
        }
        self
    }

    /// Numeric value must be >= 0.
    pub fn non_negative_i32(&mut self, field: &str, value: i32) -> &mut Self {
        if value < 0 {
            self.errors.push(format!("{field} must not be negative"));
        }
        self
    }

    /// Numeric value must be >= 0.
    pub fn non_negative_i64(&mut self, field: &str, value: i64) -> &mut Self {
        if value < 0 {
            self.errors.push(format!("{field} must not be negative"));
        }
        self
    }

    /// Numeric value must be >= 0.
    pub fn non_negative_f64(&mut self, field: &str, value: f64) -> &mut Self {
        if value < 0.0 {
            self.errors.push(format!("{field} must not be negative"));
        }
        self
    }

    /// Value must be one of the allowed options (only checked if non-empty).
    pub fn one_of(&mut self, field: &str, value: &str, options: &[&str]) -> &mut Self {
        if !value.is_empty() && !options.contains(&value) {
            self.errors
                .push(format!("{field} must be one of: {}", options.join(", ")));
        }
        self
    }

    /// Basic email format check (only checked if non-empty).
    pub fn email(&mut self, field: &str, value: &str) -> &mut Self {
        if !value.is_empty() && (!value.contains('@') || !value.contains('.')) {
            self.errors
                .push(format!("{field} is not a valid email address"));
        }
        self
    }

    /// Password strength check: min 8 chars, uppercase, lowercase, digit, special char.
    pub fn password(&mut self, field: &str, value: &str) -> &mut Self {
        if value.is_empty() {
            return self;
        }
        if value.len() < 8 {
            self.errors
                .push(format!("{field} must be at least 8 characters"));
        }
        if !value.chars().any(|c| c.is_uppercase()) {
            self.errors
                .push(format!("{field} must contain an uppercase letter"));
        }
        if !value.chars().any(|c| c.is_lowercase()) {
            self.errors
                .push(format!("{field} must contain a lowercase letter"));
        }
        if !value.chars().any(|c| c.is_ascii_digit()) {
            self.errors.push(format!("{field} must contain a digit"));
        }
        if !value
            .chars()
            .any(|c| "!@#$%^&*()_+-=[]{}|;':\",./<>?".contains(c))
        {
            self.errors.push(format!(
                "{field} must contain a special character (!@#$%^&*...)"
            ));
        }
        self
    }

    /// Finish validation. Returns Ok(()) or Err(Status::invalid_argument) with all errors joined.
    #[allow(clippy::result_large_err)]
    pub fn check(&self) -> Result<(), Status> {
        if self.errors.is_empty() {
            Ok(())
        } else {
            Err(Status::invalid_argument(self.errors.join("; ")))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_input_passes() {
        let result = Validator::new()
            .required("email", "user@example.com")
            .email("email", "user@example.com")
            .required("password", "Test1234!")
            .password("password", "Test1234!")
            .check();
        assert!(result.is_ok());
    }

    #[test]
    fn required_catches_empty() {
        let result = Validator::new().required("name", "").check();
        assert!(result.is_err());
        let msg = result.unwrap_err().message().to_string();
        assert!(msg.contains("name is required"));
    }

    #[test]
    fn required_catches_whitespace_only() {
        let result = Validator::new().required("name", "   ").check();
        assert!(result.is_err());
    }

    #[test]
    fn email_rejects_missing_at() {
        let result = Validator::new().email("email", "userexample.com").check();
        assert!(result.is_err());
    }

    #[test]
    fn email_rejects_missing_dot() {
        let result = Validator::new().email("email", "user@examplecom").check();
        assert!(result.is_err());
    }

    #[test]
    fn email_skips_empty() {
        // Empty email is not validated (use .required() to enforce)
        let result = Validator::new().email("email", "").check();
        assert!(result.is_ok());
    }

    #[test]
    fn password_too_short() {
        let result = Validator::new().password("password", "Ab1!").check();
        assert!(result.is_err());
        assert!(result.unwrap_err().message().contains("at least 8"));
    }

    #[test]
    fn password_missing_uppercase() {
        let result = Validator::new().password("password", "abcdefg1!").check();
        assert!(result.is_err());
        assert!(result.unwrap_err().message().contains("uppercase"));
    }

    #[test]
    fn password_missing_digit() {
        let result = Validator::new().password("password", "Abcdefgh!").check();
        assert!(result.is_err());
        assert!(result.unwrap_err().message().contains("digit"));
    }

    #[test]
    fn password_missing_special() {
        let result = Validator::new().password("password", "Abcdefg1").check();
        assert!(result.is_err());
        assert!(result.unwrap_err().message().contains("special"));
    }

    #[test]
    fn password_skips_empty() {
        let result = Validator::new().password("password", "").check();
        assert!(result.is_ok());
    }

    #[test]
    fn multiple_errors_joined() {
        let result = Validator::new()
            .required("email", "")
            .required("password", "")
            .check();
        assert!(result.is_err());
        let msg = result.unwrap_err().message().to_string();
        assert!(msg.contains("email is required"));
        assert!(msg.contains("password is required"));
        assert!(msg.contains("; "));
    }

    #[test]
    fn max_len_enforced() {
        let result = Validator::new().max_len("name", "abcdef", 3).check();
        assert!(result.is_err());
        assert!(result.unwrap_err().message().contains("at most 3"));
    }

    #[test]
    fn min_len_enforced() {
        let result = Validator::new().min_len("name", "ab", 5).check();
        assert!(result.is_err());
        assert!(result.unwrap_err().message().contains("at least 5"));
    }

    #[test]
    fn min_len_skips_empty() {
        let result = Validator::new().min_len("name", "", 5).check();
        assert!(result.is_ok());
    }

    #[test]
    fn one_of_valid() {
        let result = Validator::new()
            .one_of("role", "admin", &["admin", "member", "owner"])
            .check();
        assert!(result.is_ok());
    }

    #[test]
    fn one_of_invalid() {
        let result = Validator::new()
            .one_of("role", "hacker", &["admin", "member"])
            .check();
        assert!(result.is_err());
    }

    #[test]
    fn non_negative_i32_catches_negative() {
        let result = Validator::new().non_negative_i32("amount", -1).check();
        assert!(result.is_err());
    }

    #[test]
    fn non_negative_i32_allows_zero() {
        let result = Validator::new().non_negative_i32("amount", 0).check();
        assert!(result.is_ok());
    }

    #[test]
    fn non_negative_f64_catches_negative() {
        let result = Validator::new().non_negative_f64("price", -0.01).check();
        assert!(result.is_err());
    }
}
