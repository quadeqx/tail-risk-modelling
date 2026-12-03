//! Parameter validation shared by all models.

#[derive(Debug, thiserror::Error)]
pub enum ModelError {
    #[error("invalid parameter `{name}`: {reason}")]
    InvalidParameter { name: &'static str, reason: String },
    #[error("expected {expected} parameters, got {found}")]
    WrongParamCount { expected: usize, found: usize },
}

impl ModelError {
    pub fn invalid(name: &'static str, reason: impl Into<String>) -> Self {
        ModelError::InvalidParameter { name, reason: reason.into() }
    }
}

pub fn require_positive(name: &'static str, v: f64) -> Result<(), ModelError> {
    if v.is_finite() && v > 0.0 {
        Ok(())
    } else {
        Err(ModelError::invalid(name, format!("must be finite and positive, got {v}")))
    }
}

pub fn check_len(p: &[f64], expected: usize) -> Result<(), ModelError> {
    if p.len() == expected {
        Ok(())
    } else {
        Err(ModelError::WrongParamCount { expected, found: p.len() })
    }
}
