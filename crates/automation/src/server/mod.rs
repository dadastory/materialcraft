//! The MCP server (rmcp). Tool names are `snake_case`; each tool maps to one control-channel
//! method (see [`crate::rpc`]), answered in process (headless), by the open window while the
//! ArtCraft Launcher's switch lets agents use it ([`crate::live`]), or by an app started with
//! `materialcraft --control` (bridge, deprecated).

mod backend;
mod material_craft_mcp;
mod parameter;

pub use backend::Backend;
pub use material_craft_mcp::MaterialCraftMcp;
