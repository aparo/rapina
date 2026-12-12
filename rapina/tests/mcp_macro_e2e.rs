//! End-to-end smoke test for the `#[mcp_tool]` macro.
//! Verifies the macro registers a working descriptor in `inventory`,
//! that it is picked up by `McpRegistry::from_inventory()`, and that
//! the generated handle deserializes input, runs, and serializes output.
#![cfg(feature = "mcp")]

use std::sync::Arc;

use rapina::mcp::{McpRegistry, ToolConfirmation, ToolRisk};
use rapina::state::AppState;
use serde::{Deserialize, Serialize};

#[derive(Deserialize, schemars::JsonSchema)]
struct AddArgs {
    a: i64,
    b: i64,
}

#[derive(Serialize)]
struct AddResult {
    sum: i64,
}

#[rapina::mcp_tool(description = "Add two integers", risk = "read", idempotent = true)]
async fn add_numbers(args: AddArgs) -> AddResult {
    AddResult {
        sum: args.a + args.b,
    }
}

#[rapina::mcp_tool(name = "danger", description = "A write tool", risk = "write")]
async fn write_tool() -> i64 {
    42
}

#[tokio::test]
async fn macro_registers_and_invokes() {
    let registry = McpRegistry::from_inventory();

    // Descriptor was collected via inventory under the default name.
    let tool = registry
        .find_tool("add_numbers")
        .expect("add_numbers must be registered via inventory");
    assert_eq!(tool.description, "Add two integers");
    assert_eq!(tool.risk, ToolRisk::Read);
    assert_eq!(tool.confirmation, ToolConfirmation::Never);
    assert!(tool.idempotent);

    // Input schema was derived from the input type.
    let schema = &tool.input_schema;
    assert_eq!(schema["type"], "object");
    assert!(schema["properties"].get("a").is_some());
    assert!(schema["properties"].get("b").is_some());

    // The generated handle deserializes args, runs, and serializes the result.
    let state = Arc::new(AppState::new());
    let out = (tool.handle)(serde_json::json!({ "a": 2, "b": 3 }), state.clone()).await;
    assert_eq!(out["sum"], 5);

    // Invalid args produce a structured error instead of panicking.
    let err = (tool.handle)(serde_json::json!({ "a": "nope" }), state.clone()).await;
    assert!(
        err.get("error").is_some(),
        "expected error object, got {err}"
    );

    // Custom name + write risk attributes are honoured.
    let danger = registry.find_tool("danger").expect("custom-named tool");
    assert_eq!(danger.risk, ToolRisk::Write);
    assert!(registry.find_tool("write_tool").is_none());
}
