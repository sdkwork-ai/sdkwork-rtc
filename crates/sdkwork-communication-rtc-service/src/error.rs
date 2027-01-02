#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RtcContractError {
    UnsupportedCapability(String),
    Conflict(String),
    Unavailable(String),
}

impl std::fmt::Display for RtcContractError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnsupportedCapability(message) => {
                write!(formatter, "unsupported capability: {message}")
            }
            Self::Conflict(message) => write!(formatter, "conflict: {message}"),
            Self::Unavailable(message) => write!(formatter, "unavailable: {message}"),
        }
    }
}

impl std::error::Error for RtcContractError {}
