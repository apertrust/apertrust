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
//! runs on a blocking thread, since the session's waits block, one at a time. The rate
//! limit counts a call and bounds those waiting before any is handed to that thread.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

use base64::Engine as _;
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, Implementation,
    JsonObject, ListToolsResult, PaginatedRequestParams, ServerCapabilities, ServerConfig,
};
use rmcp::service::RequestContext;
use rmcp::{ErrorData, RoleServer, ServerHandler};
use tokio::task::JoinError;

use crate::access::Level;
use crate::adapter::{Adapter, Reply};
use crate::mcp_tools;
use crate::rate::{self, InFlight, Limit};

/// What the server tells a client of itself.
const INSTRUCTIONS: &str = "Apertrust edits camera raw photos without changing the files. \
    Call list_tools for the editing tools and their controls, open_photo with a raw's path, \
    get_state for its edit and history, render to see it, and, with edit access, edit to \
    change it as one step of its history, which the person can undo, and undo to take back \
    your own newest change.";

/// The server: the adapter, one call at a time, the rate limit and the calls in flight
/// (`rate.rs`), and the level it lists the MCP tools of without waiting for a call under way.
pub struct Server {
    adapter: Arc<Mutex<Adapter>>,
    limit: Mutex<Limit>,
    in_flight: InFlight,
    level: Level,
    version: String,
}

impl Server {
    /// The server of `adapter`, `version` the build's.
    pub fn new(adapter: Adapter, version: &str) -> Server {
        Server {
            level: adapter.level(),
            adapter: Arc::new(Mutex::new(adapter)),
            limit: Mutex::new(Limit::new(Instant::now())),
            in_flight: InFlight::default(),
            version: version.to_owned(),
        }
    }

    /// Calls the MCP tool `name` with `arguments` on a blocking thread: its reply, or an
    /// error result's words, `None` for a name no MCP tool has. A call over the rate limit,
    /// one naming no MCP tool too, or with [`rate::MAX_IN_FLIGHT`] already in flight, is
    /// refused here, never handed on.
    async fn run(
        &self,
        name: String,
        arguments: Option<JsonObject>,
    ) -> Result<Option<Result<Reply, String>>, JoinError> {
        let within = self
            .limit
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take(Instant::now());
        let permit = if within { self.in_flight.take() } else { None };
        let Some(permit) = permit else {
            return Ok(Some(Err(rate::too_many_calls())));
        };
        let adapter = Arc::clone(&self.adapter);
        tokio::task::spawn_blocking(move || {
            // Given back when the call ends, though the client has stopped waiting for it.
            let _permit = permit;
            let mut adapter = adapter.lock().unwrap_or_else(PoisonError::into_inner);
            adapter.call(&name, arguments)
        })
        .await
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
        let name = request.name.to_string();
        let called = self
            .run(name.clone(), request.arguments)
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::adapter;

    fn runtime() -> tokio::runtime::Runtime {
        tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap()
    }

    fn too_many(called: Result<Option<Result<Reply, String>>, JoinError>) -> bool {
        called
            .unwrap()
            .is_some_and(|reply| reply.is_err_and(|words| words.starts_with("Too many calls")))
    }

    /// With the adapter busy, the calls up to [`rate::MAX_IN_FLIGHT`] wait for it and the
    /// next is refused at once, never reaching it; the waiting ones answer when it frees.
    #[test]
    #[expect(
        clippy::await_holding_lock,
        reason = "holding the adapter across the awaits is how the test keeps it busy"
    )]
    fn a_call_past_the_calls_in_flight_is_refused_while_the_adapter_is_busy() {
        let Some(adapter) = adapter(Level::View) else {
            return;
        };
        let server = Arc::new(Server::new(adapter, "0.1.0"));
        runtime().block_on(async {
            let busy = server.adapter.lock().unwrap();
            let waiting: Vec<_> = (0..rate::MAX_IN_FLIGHT)
                .map(|_| {
                    let server = Arc::clone(&server);
                    tokio::spawn(async move { server.run("get_state".to_owned(), None).await })
                })
                .collect();
            tokio::task::yield_now().await;
            // The adapter is held, so only a refusal can answer now.
            assert!(too_many(server.run("get_state".to_owned(), None).await));
            drop(busy);
            for call in waiting {
                assert!(!too_many(call.await.unwrap()));
            }
            // The permits are back.
            assert!(!too_many(server.run("get_state".to_owned(), None).await));
        });
    }

    /// Calls past the burst are refused, one naming no MCP tool counted as any.
    #[test]
    fn calls_past_the_burst_are_refused_even_for_an_unknown_tool() {
        let Some(adapter) = adapter(Level::View) else {
            return;
        };
        let server = Server::new(adapter, "0.1.0");
        runtime().block_on(async {
            let mut refused = None;
            for _ in 0..=rate::BURST as usize {
                refused = Some(server.run("no_such_tool".to_owned(), None).await);
            }
            assert!(too_many(refused.unwrap()));
        });
    }
}
