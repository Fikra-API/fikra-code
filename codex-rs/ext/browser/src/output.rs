//! Model-facing results.

use codex_extension_api::ToolOutput;
use codex_extension_api::ToolPayload;
use codex_protocol::models::FunctionCallOutputContentItem;
use codex_protocol::models::FunctionCallOutputPayload;
use codex_protocol::models::ImageDetail;
use codex_protocol::models::ImageReference;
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

    /// A screenshot: the caption names the saved path, and the image itself is
    /// attached so a vision-capable model actually sees the page.
    pub(crate) fn screenshot(caption: String, png_base64: &str) -> Self {
        let mut items = Vec::with_capacity(2);
        items.push(FunctionCallOutputContentItem::InputText { text: caption });
        items.push(FunctionCallOutputContentItem::InputImage {
            image: ImageReference::Inline {
                image_url: format!("data:image/png;base64,{png_base64}"),
            },
            detail: Some(ImageDetail::High),
        });
        Self {
            payload: FunctionCallOutputPayload::from_content_items(items),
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

    /// Screenshots are page content, so they must not poison memory extraction.
    fn contains_external_context(&self) -> bool {
        true
    }

    fn to_response_item(&self, call_id: &str, _payload: &ToolPayload) -> ResponseInputItem {
        ResponseInputItem::FunctionCallOutput {
            call_id: call_id.to_string(),
            output: self.payload.clone(),
        }
    }
}
