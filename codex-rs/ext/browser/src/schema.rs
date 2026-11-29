//! JSON schemas for the browser tools.

use serde_json::Value;
use serde_json::json;

pub(crate) fn navigate_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "url": {
                "type": "string",
                "description": "Absolute URL to open. http, https, file and about are allowed."
            }
        },
        "required": ["url"],
        "additionalProperties": false
    })
}

pub(crate) fn read_page_schema() -> Value {
    json!({
        "type": "object",
        "properties": {},
        "additionalProperties": false
    })
}

pub(crate) fn screenshot_schema() -> Value {
    json!({
        "type": "object",
        "properties": {},
        "additionalProperties": false
    })
}
