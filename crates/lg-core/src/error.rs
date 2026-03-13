use lg_types::SchemaRegistryError;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum CoreError {
    #[error(transparent)]
    Schema(#[from] SchemaRegistryError),
    #[error("event ordering violation")]
    OrderingViolation,
    #[error("event not found")]
    EventNotFound,
}
