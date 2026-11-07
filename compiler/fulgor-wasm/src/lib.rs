//! # Fulgor WASM
//!
//! WebAssembly bindings for client-side SQL syntax and semantic firewall validation
//! directly inside web browsers (Vue 3 / Monaco Editor).

use std::str::FromStr;
use wasm_bindgen::prelude::*;

use fulgor_ast::verify_and_rewrite;
use fulgor_core::{Dialect, ProblemSpec};

/// Client-side validation result returned to JavaScript / Monaco Editor.
#[wasm_bindgen]
#[derive(Debug)]
pub struct ClientValidationResult {
    is_valid: bool,
    error_message: Option<String>,
}

#[wasm_bindgen]
impl ClientValidationResult {
    #[wasm_bindgen(getter)]
    pub fn is_valid(&self) -> bool {
        self.is_valid
    }

    #[wasm_bindgen(getter)]
    pub fn error_message(&self) -> Option<String> {
        self.error_message.clone()
    }
}

/// Validates SQL query syntax and basic security directly inside the browser thread.
#[wasm_bindgen]
pub fn validate_query_in_browser(
    sql: &str,
    dialect_str: &str,
    problem_spec_json: &str,
) -> ClientValidationResult {
    let dialect = match Dialect::from_str(dialect_str) {
        Ok(d) => d,
        Err(e) => {
            return ClientValidationResult {
                is_valid: false,
                error_message: Some(format!("Invalid dialect: {e}")),
            };
        }
    };

    let problem: ProblemSpec = serde_json::from_str(problem_spec_json).unwrap_or_default();

    match verify_and_rewrite(sql, &problem, dialect, "preview") {
        Ok(_) => ClientValidationResult {
            is_valid: true,
            error_message: None,
        },
        Err(e) => ClientValidationResult {
            is_valid: false,
            error_message: Some(e.to_string()),
        },
    }
}
