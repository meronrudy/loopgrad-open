use thiserror::Error;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum StoreError {
    #[error("node id {0} does not exist")]
    UnknownNode(u64),
    #[error("node label '{0}' does not exist")]
    UnknownNodeLabel(String),
    #[error("invalid temporal range: valid_to ({valid_to}) is before valid_from ({valid_from})")]
    InvalidTemporalRange { valid_from: u64, valid_to: u64 },
}
