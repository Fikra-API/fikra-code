//! Model-facing results.

use codex_extension_api::ToolOutput;
use codex_extension_api::ToolPayload;
use codex_protocol::models::FunctionCallOutputContentItem;
use codex_protocol::models::FunctionCallOutputPayload;
use codex_protocol::models::ResponseInputItem;

/// A text result: a page summary, an error, or a screenshot path.
pub(crate) struct BrowserTextOutput {
    payload: FunctionCallOutputPayload,
}

impl BrowserTextOutput {
    pub(crate) fn ok(text: String) -> Self {
        Self {
            payload: FunctionCallOutputPayload::from_content_items(vec![
                FunctionCallOutputContentItem::InputText { text },
            ]),
        }
    }

    pub(crate) fn error(text: String) -> Self {
        Self {
            payload: FunctionCallOutputPayload {
                success: Some(false),
                ..FunctionCallOutputPayload::from_text(text)
            },
        }
    }
}

impl ToolOutput for BrowserTextOutput {
    fn log_output(&self) -> String {
        "[browser output]".to_string()
    }

    fn success_for_logging(&self) -> bool {
        self.payload.success.unwrap_or(true)
    }

    fn to_response_item(&self, call_id: &str, _payload: &ToolPayload) -> ResponseInputItem {
        ResponseInputItem::FunctionCallOutput {
            call_id: call_id.to_string(),
            output: self.payload.clone(),
        }
    }
}
