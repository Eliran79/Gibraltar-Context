use serde::{Deserialize, Serialize};

/// Hook input from Claude Code (UserPromptSubmit event)
#[derive(Debug, Deserialize)]
pub struct HookInput {
    pub session_id: String,
    pub transcript_path: String,
    pub hook_event_name: String,
    #[serde(default)]
    pub prompt: Option<String>,
    #[serde(default)]
    pub source: Option<String>,
}

/// Hook-specific output structure for UserPromptSubmit
#[derive(Debug, Serialize)]
pub struct HookSpecificOutput {
    #[serde(rename = "hookEventName")]
    pub hook_event_name: String,
    #[serde(rename = "additionalContext", skip_serializing_if = "Option::is_none")]
    pub additional_context: Option<String>,
}

/// Hook output to Claude Code
#[derive(Debug, Serialize)]
pub struct HookOutput {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub decision: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    #[serde(rename = "hookSpecificOutput")]
    pub hook_specific_output: HookSpecificOutput,
}

impl HookOutput {
    pub fn allow() -> Self {
        Self {
            decision: None,
            reason: None,
            hook_specific_output: HookSpecificOutput {
                hook_event_name: "UserPromptSubmit".to_string(),
                additional_context: None,
            },
        }
    }

    pub fn allow_with_warning(message: String) -> Self {
        Self {
            decision: None,
            reason: None,
            hook_specific_output: HookSpecificOutput {
                hook_event_name: "UserPromptSubmit".to_string(),
                additional_context: Some(message),
            },
        }
    }

    pub fn block(reason: String, message: String) -> Self {
        Self {
            decision: Some("block".to_string()),
            reason: Some(reason),
            hook_specific_output: HookSpecificOutput {
                hook_event_name: "UserPromptSubmit".to_string(),
                additional_context: Some(message),
            },
        }
    }
}
