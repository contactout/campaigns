use laravel::validation::PasswordRule;

/// Production requires 12 characters with mixed case, numbers and symbols, and other environments
/// only the framework's minimum, matching the PHP application...
pub fn rule() -> PasswordRule {
    if is_production() {
        PasswordRule::min(12).letters().mixed_case().numbers().symbols()
    } else {
        PasswordRule::min(8)
    }
}

/// The `passwordrules` attribute that password managers read when suggesting a password.
pub fn rules_attribute() -> &'static str {
    if is_production() {
        "minlength: 12; required: lower; required: upper; required: digit; required: special;"
    } else {
        "minlength: 8;"
    }
}

fn is_production() -> bool {
    laravel::config().app.env.is_production()
}
