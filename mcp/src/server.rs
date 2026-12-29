#[cfg(test)]
mod tests;

use std::future;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock};

use rmcp::handler::server::common::reject_cursor;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{
    CacheScope, CallToolResult, ContentBlock, Implementation, ListToolsResult,
    PaginatedRequestParams, ProtocolVersion, ServerCapabilities, ServerConfig,
};
use rmcp::service::RequestContext;
use rmcp::{ErrorData, RoleServer, ServerHandler, schemars, tool, tool_handler, tool_router};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::docs::Docs;
use crate::error::Error;
use crate::process::Launcher;
use crate::protocol::Reply;
use crate::worlds::Worlds;

#[derive(Debug, Clone)]
pub struct Server {
    worlds: Arc<Worlds>,
    docs: Arc<LazyLock<Result<Docs, regex::Error>>>,
    guided: Arc<AtomicBool>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct RunArguments {
    #[schemars(description = "The Nucleoid code to run: one statement or a whole program.")]
    code: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        with = "String",
        description = "The id of the world to go on in, exactly as an earlier result gave it. Leave it out to start a new world. You cannot choose an id."
    )]
    world_id: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct InspectArguments {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        with = "String",
        description = "The id of the world to look at. Leave it out to list the worlds."
    )]
    world_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        with = "View",
        description = "`state`, the default, shows the variables and instances as they are now. `source` returns the program that builds this world."
    )]
    view: Option<View>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
#[schemars(inline)]
enum View {
    State,
    Source,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct UndoArguments {
    #[schemars(description = "The id of the world whose last change is undone.")]
    world_id: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct DocsArguments {
    #[schemars(
        description = "What to look up, in a few words or as syntax, such as `count with a condition` or `:=`."
    )]
    query: String,
}

#[tool_router]
impl Server {
    #[must_use]
    pub fn new(launcher: Launcher) -> Self {
        Self {
            worlds: Arc::new(Worlds::new(launcher)),
            docs: Arc::new(LazyLock::new(Docs::new)),
            guided: Arc::default(),
        }
    }

    #[tool(
        name = "nucleoid_run",
        description = include_str!("texts/run.md"),
        annotations(
            title = "Run Nucleoid code",
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = false,
            open_world_hint = false
        )
    )]
    async fn run(
        &self,
        Parameters(RunArguments { code, world_id }): Parameters<RunArguments>,
        context: RequestContext<RoleServer>,
    ) -> CallToolResult {
        let guided = self.guided.load(Ordering::Relaxed);
        let run = async {
            let world = given(world_id.as_deref());
            let reply = self.worlds.run(world, code, guided).await?;
            Ok(answer(reply))
        };
        until_cancelled(&context, run).await
    }

    #[tool(
        name = "nucleoid_inspect",
        description = include_str!("texts/inspect.md"),
        annotations(
            title = "Look at a Nucleoid world",
            read_only_hint = true,
            open_world_hint = false
        )
    )]
    async fn inspect(
        &self,
        Parameters(InspectArguments { world_id, view }): Parameters<InspectArguments>,
        context: RequestContext<RoleServer>,
    ) -> CallToolResult {
        let look = async {
            match (given(world_id.as_deref()), view.unwrap_or(View::State)) {
                (None, _) => Ok(json_text(&self.worlds.list().await)),
                (Some(world), View::State) => Ok(answer(self.worlds.state(world).await?)),
                (Some(world), View::Source) => Ok(plain_text(self.worlds.source(world).await?)),
            }
        };
        until_cancelled(&context, look).await
    }

    #[tool(
        name = "nucleoid_undo",
        description = include_str!("texts/undo.md"),
        annotations(
            title = "Undo the last change of a Nucleoid world",
            read_only_hint = false,
            destructive_hint = true,
            idempotent_hint = false,
            open_world_hint = false
        )
    )]
    async fn undo(
        &self,
        Parameters(UndoArguments { world_id }): Parameters<UndoArguments>,
        context: RequestContext<RoleServer>,
    ) -> CallToolResult {
        let undo = async { Ok(json_text(&self.worlds.undo(world_id.trim()).await?)) };
        until_cancelled(&context, undo).await
    }

    #[tool(
        name = "nucleoid_guide",
        description = include_str!("texts/guide-tool.md"),
        annotations(
            title = "Read the Nucleoid guide",
            read_only_hint = true,
            open_world_hint = false
        )
    )]
    async fn guide(&self) -> CallToolResult {
        self.guided.store(true, Ordering::Relaxed);
        plain_text(Docs::guide().to_owned())
    }

    #[tool(
        name = "nucleoid_docs",
        description = include_str!("texts/docs.md"),
        annotations(
            title = "Search the Nucleoid documentation",
            read_only_hint = true,
            open_world_hint = false
        )
    )]
    async fn docs(
        &self,
        Parameters(DocsArguments { query }): Parameters<DocsArguments>,
    ) -> CallToolResult {
        match &**self.docs {
            Ok(docs) => plain_text(docs.search(query.trim())),
            Err(error) => CallToolResult::error(vec![ContentBlock::text(error.to_string())]),
        }
    }
}

#[tool_handler]
impl ServerHandler for Server {
    fn get_info(&self) -> ServerConfig {
        let implementation = Implementation::new("nucleoid", crate::VERSION)
            .with_title("Nucleoid")
            .with_description(env!("CARGO_PKG_DESCRIPTION"))
            .with_website_url(env!("CARGO_PKG_REPOSITORY"));
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(implementation)
            .with_instructions(include_str!("texts/instructions.md"))
    }

    fn list_tools(
        &self,
        request: Option<PaginatedRequestParams>,
        context: RequestContext<RoleServer>,
    ) -> impl Future<Output = Result<ListToolsResult, ErrorData>> + Send + '_ {
        let has_cache_hints = context
            .protocol_version()
            .is_some_and(|version| version >= ProtocolVersion::V_2026_07_28);
        let tools = ListToolsResult {
            ttl_ms: has_cache_hints.then_some(0),
            cache_scope: has_cache_hints.then_some(CacheScope::Public),
            ..ListToolsResult::with_all_items(Self::tool_router().list_all())
        };
        future::ready(reject_cursor(request.as_ref()).map(|()| tools))
    }
}

async fn until_cancelled(
    context: &RequestContext<RoleServer>,
    work: impl Future<Output = Result<CallToolResult, Error>>,
) -> CallToolResult {
    tokio::select! {
        biased;
        () = context.ct.cancelled() => CallToolResult::error(Vec::new()),
        outcome = work => outcome.unwrap_or_else(|error| refusal(&error)),
    }
}

fn answer(reply: Reply) -> CallToolResult {
    let content = vec![ContentBlock::text(reply.text)];
    if reply.failed {
        CallToolResult::error(content)
    } else {
        CallToolResult::success(content)
    }
}

fn refusal(error: &Error) -> CallToolResult {
    let problem = json!({ "error": { "kind": error.kind(), "message": error.to_string() } });
    CallToolResult::error(vec![ContentBlock::text(problem.to_string())])
}

fn plain_text(text: String) -> CallToolResult {
    CallToolResult::success(vec![ContentBlock::text(text)])
}

fn json_text(value: &impl Serialize) -> CallToolResult {
    match serde_json::to_string(value) {
        Ok(text) => plain_text(text),
        Err(error) => CallToolResult::error(vec![ContentBlock::text(error.to_string())]),
    }
}

fn given(argument: Option<&str>) -> Option<&str> {
    argument.map(str::trim).filter(|text| !text.is_empty())
}
