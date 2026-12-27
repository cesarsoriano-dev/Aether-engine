pub const MIN_PASSWORD_LEN: usize = 8;
pub const RECOMMENDED_PASSWORD_LEN: usize = 12;
pub const MAX_PASSWORD_LEN: usize = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PasswordStrength {
    Weak,
    Fair,
    Good,
    Strong,
}

impl PasswordStrength {
    #[must_use]
    pub const fn level(self) -> u8 {
        match self {
            Self::Weak => 1,
            Self::Fair => 2,
            Self::Good => 3,
            Self::Strong => 4,
        }
    }

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Weak => "weak",
            Self::Fair => "fair",
            Self::Good => "good",
            Self::Strong => "strong",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PasswordPolicyReport {
    pub strength: PasswordStrength,
    pub score: u8,
    pub length: usize,
    pub meets_min_length: bool,
    pub meets_recommended_length: bool,
    pub has_lowercase: bool,
    pub has_uppercase: bool,
    pub has_digit: bool,
    pub has_symbol: bool,
    pub contains_username: bool,
    pub matches_current: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PasswordPolicyRejection {
    TooShort,
    TooLong,
    MatchesUsername,
    Unchanged,
    Mismatch,
    InvalidCharacters,
}

impl PasswordPolicyRejection {
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::TooShort => "too_short",
            Self::TooLong => "too_long",
            Self::MatchesUsername => "matches_username",
            Self::Unchanged => "unchanged",
            Self::Mismatch => "mismatch",
            Self::InvalidCharacters => "invalid_characters",
        }
    }
}

#[must_use]
pub fn evaluate_password_strength(
    password: &str,
    username: &str,
    current_password: Option<&str>,
) -> PasswordPolicyReport {
    let length = password.chars().count();
    let has_lowercase = password.chars().any(char::is_lowercase);
    let has_uppercase = password.chars().any(char::is_uppercase);
    let has_digit = password.chars().any(|ch| ch.is_ascii_digit());
    let has_symbol = password
        .chars()
        .any(|ch| !ch.is_alphanumeric() && !ch.is_control());
    let diversity = u8::from(has_lowercase)
        + u8::from(has_uppercase)
        + u8::from(has_digit)
        + u8::from(has_symbol);
    let contains_username = password_contains_username(password, username);
    let matches_current =
        current_password.is_some_and(|cur| !cur.is_empty() && constant_time_eq_str(password, cur));
    let meets_min_length = length >= MIN_PASSWORD_LEN;
    let meets_recommended_length = length >= RECOMMENDED_PASSWORD_LEN;

    let (strength, score) = if length == 0 {
        (PasswordStrength::Weak, 0)
    } else if !meets_min_length || contains_username || matches_current {
        (PasswordStrength::Weak, 1)
    } else if (length >= RECOMMENDED_PASSWORD_LEN && diversity >= 3)
        || (length >= 16 && diversity >= 2)
    {
        (PasswordStrength::Strong, 4)
    } else if (length >= 10 && diversity >= 3)
        || (length >= RECOMMENDED_PASSWORD_LEN && diversity >= 2)
    {
        (PasswordStrength::Good, 3)
    } else if diversity >= 2 || length >= 10 {
        (PasswordStrength::Fair, 2)
    } else {
        (PasswordStrength::Weak, 1)
    };

    PasswordPolicyReport {
        strength,
        score,
        length,
        meets_min_length,
        meets_recommended_length,
        has_lowercase,
        has_uppercase,
        has_digit,
        has_symbol,
        contains_username,
        matches_current,
    }
}

pub fn validate_password_change(
    username: &str,
    current_password: &str,
    new_password: &str,
    confirm_password: &str,
) -> Result<PasswordPolicyReport, PasswordPolicyRejection> {
    if !constant_time_eq_str(new_password, confirm_password) {
        return Err(PasswordPolicyRejection::Mismatch);
    }
    if new_password
        .bytes()
        .any(|byte| byte == 0 || byte == b'\n' || byte == b'\r')
    {
        return Err(PasswordPolicyRejection::InvalidCharacters);
    }
    let length = new_password.chars().count();
    if length < MIN_PASSWORD_LEN {
        return Err(PasswordPolicyRejection::TooShort);
    }
    if length > MAX_PASSWORD_LEN {
        return Err(PasswordPolicyRejection::TooLong);
    }
    if password_contains_username(new_password, username) {
        return Err(PasswordPolicyRejection::MatchesUsername);
    }
    if !current_password.is_empty() && constant_time_eq_str(new_password, current_password) {
        return Err(PasswordPolicyRejection::Unchanged);
    }
    Ok(evaluate_password_strength(
        new_password,
        username,
        Some(current_password),
    ))
}

#[must_use]
pub fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    let max_len = left.len().max(right.len());
    let mut diff = usize::from(left.len() != right.len());
    for idx in 0..max_len {
        let a = left.get(idx).copied().unwrap_or(0);
        let b = right.get(idx).copied().unwrap_or(0);
        diff |= usize::from(a ^ b);
    }
    diff == 0
}

#[must_use]
pub fn constant_time_eq_str(left: &str, right: &str) -> bool {
    constant_time_eq(left.as_bytes(), right.as_bytes())
}

fn password_contains_username(password: &str, username: &str) -> bool {
    let clean_user = username.trim().to_ascii_lowercase();
    if clean_user.is_empty() {
        return false;
    }
    let lower_pass = password.to_ascii_lowercase();
    if lower_pass == clean_user {
        return true;
    }
    clean_user.len() >= 3 && lower_pass.contains(&clean_user)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evaluates_all_four_strength_tiers() {
        let empty = evaluate_password_strength("", "alice", None);
        assert_eq!(empty.score, 0);
        assert_eq!(empty.strength, PasswordStrength::Weak);

        let weak = evaluate_password_strength("short1", "alice", None);
        assert_eq!(weak.strength, PasswordStrength::Weak);
        assert!(!weak.meets_min_length);

        let fair = evaluate_password_strength("simple12", "alice", None);
        assert_eq!(fair.strength, PasswordStrength::Fair);
        assert_eq!(fair.score, 2);

        let good = evaluate_password_strength("Forest2026", "alice", None);
        assert_eq!(good.strength, PasswordStrength::Good);
        assert_eq!(good.score, 3);

        let strong = evaluate_password_strength("Forest!River#2026", "alice", None);
        assert_eq!(strong.strength, PasswordStrength::Strong);
        assert_eq!(strong.score, 4);
        assert!(strong.meets_recommended_length);
    }

    #[test]
    fn rejects_short_username_unchanged_and_mismatch() {
        assert_eq!(
            validate_password_change("alice", "OldPass!123", "abc123", "abc123"),
            Err(PasswordPolicyRejection::TooShort)
        );
        assert_eq!(
            validate_password_change("alice", "OldPass!123", "SuperAlice#2026", "SuperAlice#2026"),
            Err(PasswordPolicyRejection::MatchesUsername)
        );
        assert_eq!(
            validate_password_change("alice", "OldPass!123", "OldPass!123", "OldPass!123"),
            Err(PasswordPolicyRejection::Unchanged)
        );
        assert_eq!(
            validate_password_change("alice", "OldPass!123", "NewValid!2026", "Different!2026"),
            Err(PasswordPolicyRejection::Mismatch)
        );
        assert_eq!(
            validate_password_change("alice", "OldPass!123", "NewPass\n12345", "NewPass\n12345"),
            Err(PasswordPolicyRejection::InvalidCharacters)
        );
    }

    #[test]
    fn accepts_valid_strong_password_change() {
        let result =
            validate_password_change("alice", "OldPass!123", "Cedar$Moon9942", "Cedar$Moon9942");
        assert!(result.is_ok());
        if let Ok(report) = result {
            assert_eq!(report.strength, PasswordStrength::Strong);
            assert_eq!(report.score, 4);
        }
    }

    #[test]
    fn constant_time_eq_compares_bytes_accurately() {
        assert!(constant_time_eq(b"token-abc", b"token-abc"));
        assert!(!constant_time_eq(b"token-abc", b"token-abd"));
        assert!(!constant_time_eq(b"token-abc", b"token-abcd"));
    }
}
