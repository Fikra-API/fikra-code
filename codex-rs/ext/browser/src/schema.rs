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

pub(crate) fn click_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "selector": {
                "type": "string",
                "description": "CSS selector for the element to click, for example `button[type=submit]`."
            }
        },
        "required": ["selector"],
        "additionalProperties": false
    })
}

pub(crate) fn type_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "selector": {
                "type": "string",
                "description": "CSS selector for the input or textarea."
            },
            "text": {
                "type": "string",
                "description": "Text to enter. Replaces the current value."
            },
            "submit": {
                "type": "boolean",
                "description": "Submit the surrounding form after typing. Defaults to false."
            }
        },
        "required": ["selector", "text"],
        "additionalProperties": false
    })
}

pub(crate) fn scroll_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "dx": { "type": "integer", "description": "Horizontal pixels. Defaults to 0." },
            "dy": { "type": "integer", "description": "Vertical pixels. Positive scrolls down. Defaults to one viewport." }
        },
        "additionalProperties": false
    })
}

pub(crate) fn back_schema() -> Value {
    json!({
        "type": "object",
        "properties": {},
        "additionalProperties": false
    })
}
