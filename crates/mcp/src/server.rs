// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
//
// This program is free software: you can redistribute it and/or modify
// it under the terms of the GNU General Public License as published by
// the Free Software Foundation, either version 3 of the License, or
// (at your option) any later version.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
// GNU General Public License for more details.
//
// You should have received a copy of the GNU General Public License
// along with this program.  If not, see <http://www.gnu.org/licenses/>.

//! The adapter behind `rmcp`'s server, over stdio: MCP revision 2026-07-28, the stateless
//! one, or an older client's `initialize` handshake, as `rmcp` negotiates them. Each call
//! runs on a blocking thread, since the session's waits block, one at a time.

use std::sync::{Arc, Mutex, PoisonError};

use base64::Engine as _;
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, Implementation,
    ListToolsResult, PaginatedRequestParams, ServerCapabilities, ServerConfig,
};
use rmcp::service::RequestContext;
use rmcp::{ErrorData, RoleServer, ServerHandler};

use crate::access::Level;
use crate::adapter::{Adapter, Reply};
use crate::mcp_tools;

/// What the server tells a client of itself.
const INSTRUCTIONS: &str = "Apertrust edits camera raw photos without changing the files. \
    Call list_tools for the editing tools and their controls, open_photo with a raw's path, \
    get_state for its edit and history, render to see it, and, with edit access, edit to \
    change it as one step of its history, which the person can undo, and undo to take back \
    your own newest change.";

/// The server: the adapter, one call at a time, and the level it lists the MCP tools of
/// without waiting for a call under way.
pub struct Server {
    adapter: Arc<Mutex<Adapter>>,
    level: Level,
    version: String,
}

impl Server {
    /// The server of `adapter`, `version` the build's.
    pub fn new(adapter: Adapter, version: &str) -> Server {
        Server {
            level: adapter.level(),
            adapter: Arc::new(Mutex::new(adapter)),
            version: version.to_owned(),
        }
    }
}

impl ServerHandler for Server {
    fn get_info(&self) -> ServerConfig {
        let capabilities = ServerCapabilities::builder().enable_tools().build();
        ServerConfig::new(capabilities)
            .with_server_info(Implementation::new("apertrust-mcp", self.version.clone()))
            .with_instructions(INSTRUCTIONS)
    }

    async fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        Ok(ListToolsResult::with_all_items(mcp_tools::listed(
            self.level,
        )))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let adapter = Arc::clone(&self.adapter);
        let name = request.name.clone();
        let called = tokio::task::spawn_blocking(move || {
            let mut adapter = adapter.lock().unwrap_or_else(PoisonError::into_inner);
            adapter.call(&request.name, request.arguments)
        })
        .await
        .map_err(|error| ErrorData::internal_error(error.to_string(), None))?;
        let result = match called {
            None => {
                return Err(ErrorData::invalid_params(
                    format!("no MCP tool {name}"),
                    None,
                ));
            }
            Some(Ok(Reply::Json(json))) => {
                CallToolResult::success(vec![ContentBlock::text(json.to_string())])
            }
            Some(Ok(Reply::Image { png, json })) => {
                let data = base64::engine::general_purpose::STANDARD.encode(png);
                CallToolResult::success(vec![
                    ContentBlock::image(data, "image/png"),
                    ContentBlock::text(json.to_string()),
                ])
            }
            Some(Err(words)) => CallToolResult::error(vec![ContentBlock::text(words)]),
        };
        Ok(result.into())
    }
}
