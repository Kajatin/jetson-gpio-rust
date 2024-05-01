use thiserror::Error;

#[derive(Error, Debug)]
pub enum GpioError {
    #[error("model not supported")]
    UnsupportedModel,
    #[error("insufficient module revision")]
    ModuleRevision,
    #[error("invalid model")]
    InvalidModel,
}
