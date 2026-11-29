mod actor;
mod plugins;
mod read;
mod registry;
mod server;
mod signing;
mod workflow;
mod workspace;

use rmcp::{
    ErrorData, RoleServer, ServerHandler, ServiceExt,
    model::{
        CallToolRequestParams, CallToolResponse, CallToolResult, Implementation, ListToolsResult,
        PaginatedRequestParams, ServerCapabilities, ServerConfig, Tool,
    },
    service::RequestContext,
};
use serde_json::Value;
use std::{path::Path, sync::Arc};
struct Stdio(Arc<server::Server>);

impl ServerHandler for Stdio {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("office-mcp",env!("CARGO_PKG_VERSION")))
            .with_instructions("office_get_capabilities で対応ツールを確認し、変更前に文書の revision を取得してください。")
    }
    async fn list_tools(
        &self,
        request: Option<PaginatedRequestParams>,
        _: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        if request.is_some_and(|r| r.cursor.is_some()) {
            return Err(ErrorData::invalid_params("ツール一覧は1ページです。", None));
        }
        Ok(ListToolsResult::with_all_items(
            registry::TOOLS
                .values()
                .map(|e| e.tool.clone())
                .chain(self.0.plugins.tools.values().map(|e| e.tool.clone()))
                .collect(),
        ))
    }
    fn get_tool(&self, name: &str) -> Option<Tool> {
        registry::TOOLS
            .get(name)
            .map(|e| e.tool.clone())
            .or_else(|| self.0.plugins.tools.get(name).map(|e| e.tool.clone()))
    }
    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        _: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let app = Arc::clone(&self.0);
        let v = tokio::task::spawn_blocking(move || {
            app.call(
                &request.name,
                Value::Object(request.arguments.unwrap_or_default()),
            )
        })
        .await
        .map_err(|e| ErrorData::internal_error(e.to_string(), None))?;
        let result = if v["ok"] == true {
            CallToolResult::structured(v)
        } else {
            CallToolResult::structured_error(v)
        };
        Ok(result.into())
    }
}
#[tokio::main(worker_threads = 2)]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let path = match args.as_slice() {
        [flag] if flag == "--print-registry" => {
            println!("{}", serde_json::to_string_pretty(&registry::catalog())?);
            return Ok(());
        }
        [path] => path,
        [flag, path] if flag == "--workspace" => path,
        _ => {
            return Err(
                "使い方: office-mcp <ワークスペース> または office-mcp --print-registry".into(),
            );
        }
    };
    let server = Stdio(Arc::new(server::Server::new(Path::new(path))?));
    server
        .serve(rmcp::transport::stdio())
        .await?
        .waiting()
        .await?;
    Ok(())
}
