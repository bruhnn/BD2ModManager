#[derive(Debug, thiserror::Error)]
pub enum SupporterError {
    #[error("Could not reach the supporter server: {0}")]
    Network(#[from] reqwest::Error),
    #[error("Supporter server returned status {status}")]
    BadStatus { status: u16 },
    /// The code or AFDIAN order number does not exist or is malformed.
    #[error("Code or order number not found")]
    InvalidCode,
    /// Used on another device, expired, or disabled.
    #[error("This activation is used on another device, expired, or disabled")]
    ActivationUnavailable,
    /// The AFDIAN order exists but does not include supporter access.
    #[error("This order does not include supporter access")]
    OrderNotEligible,
    /// Any other server error. `code` is the server's exact error, shown small for support.
    #[error("Activation failed ({code})")]
    ActivationFailed { code: String },
    
}

impl SupporterError {
    /// Groups the server's specific /redeem error codes into the few the user needs to act on.
    pub fn from_redeem_code(code: &str) -> Self {
        match code {
            "invalidCode" | "invalidCodeFormat" | "activationCodeNotFound" | "orderNotFound" => Self::InvalidCode,
            "activationUnavailable" => Self::ActivationUnavailable,
            "orderNotEligible" => Self::OrderNotEligible,
            other => Self::ActivationFailed { code: other.to_string() },
        }
    }
}

impl serde::Serialize for SupporterError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        use serde::ser::SerializeStruct;
        use serde_json::json;

        let (type_, details) = match self {
            SupporterError::Network(error) => {
                let kind = if error.is_timeout() {
                    "Timeout"
                } else if error.is_connect() {
                    "Connect"
                } else if error.is_decode() {
                    "Decode"
                } else {
                    "Other"
                };
                ("Network", json!({ "kind": kind }))
            }
            SupporterError::BadStatus { status } => ("BadStatus", json!({ "status": status })),
            SupporterError::InvalidCode => ("InvalidCode", json!({})),
            SupporterError::ActivationUnavailable => ("ActivationUnavailable", json!({})),
            SupporterError::OrderNotEligible => ("OrderNotEligible", json!({})),
            SupporterError::ActivationFailed { code } => ("ActivationFailed", json!({ "code": code })),
        };

        let mut s = serializer.serialize_struct("SupporterError", 3)?;
        s.serialize_field("type", type_)?;
        s.serialize_field("details", &details)?;
        s.serialize_field("message", &self.to_string())?;
        s.end()
    }
}
