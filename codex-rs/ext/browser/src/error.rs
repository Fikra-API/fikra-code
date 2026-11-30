use codex_extension_api::FunctionCallError;

/// One browser failure, phrased for the model rather than the user.
#[derive(Debug)]
pub enum BrowserError {
    /// Chromium could not be found or started.
    Launch(String),
    /// The DevTools endpoint did not answer, or answered wrongly.
    Protocol(String),
    /// The page did something we did not expect (bad selector, timeout).
    Page(String),
}

impl BrowserError {
    pub fn launch(message: impl Into<String>) -> Self {
        Self::Launch(message.into())
    }

    pub fn protocol(message: impl Into<String>) -> Self {
        Self::Protocol(message.into())
    }

    pub fn page(message: impl Into<String>) -> Self {
        Self::Page(message.into())
    }

    pub fn message(&self) -> &str {
        match self {
            Self::Launch(message) | Self::Protocol(message) | Self::Page(message) => message,
        }
    }
}

impl std::error::Error for BrowserError {}

impl std::fmt::Display for BrowserError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message())
    }
}

impl From<BrowserError> for FunctionCallError {
    fn from(error: BrowserError) -> Self {
        FunctionCallError::RespondToModel(format!("browser: {}", error.message()))
    }
}
