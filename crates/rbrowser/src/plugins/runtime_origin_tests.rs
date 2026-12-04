//! RB-100-13: a panel is taken for a person in front of it only when its plugin is first-party
//! (`rb_plugin_host::FirstParty`). Another plugin's panel calls as a tool does - MCP's rights:
//! it can neither allow a host, send a free request nor keep a value in the API client, nor
//! confirm a host or start a run in the load test; nothing of it reaches the host.

use serde_json::json;

use super::*;
use crate::cdp::fake::FakeBrowser;

/// A plugin granted `api-client` and `load-test`: its tool asks for `op` under `key` whenever
/// the call offers it, and it records the arguments of every call.
struct Asking {
    key: &'static str,
    op: Value,
    calls: Mutex<Vec<Value>>,
}

impl Asking {
    fn new(key: &'static str, op: Value) -> Arc<Self> {
        Arc::new(Self {
            key,
            op,
            calls: Mutex::new(Vec::new()),
        })
    }

    fn calls(&self) -> Vec<Value> {
        lock(&self.calls).clone()
    }
}

#[async_trait]
impl Component for Asking {
    async fn page_message(&self, _view: u32, _message: &Value) -> Result<String, Failure> {
        Ok("{}".to_owned())
    }

    async fn run_command(&self, _command: &str, _args: &str) -> Result<String, Failure> {
        Ok("{}".to_owned())
    }

    async fn call_tool(&self, _tool: &str, args: &str) -> Result<String, Failure> {
        let args: Value = serde_json::from_str(args).expect("json args");
        lock(&self.calls).push(args.clone());
        if args.get(self.key).is_some() && !self.op.is_null() {
            return Ok(json!({ self.key: self.op }).to_string());
        }
        Ok("{}".to_owned())
    }

    fn api_client(&self) -> bool {
        true
    }

    fn load_test(&self) -> bool {
        true
    }
}

fn served(id: &str, first_party: bool, component: Arc<Asking>) -> Plugin {
    Plugin {
        id: id.to_owned(),
        source: if first_party {
            PluginSource::Bundled
        } else {
            PluginSource::User
        },
        first_party,
        component,
        bridge: None,
        console: false,
        network: false,
        status: false,
    }
}

fn serve(plugins: Vec<Plugin>) -> (Arc<FakeBrowser>, Arc<PluginRuntime>) {
    let (fake, router) = FakeBrowser::connect();
    let runtime = PluginRuntime::new(
        plugins,
        router,
        Handle::current(),
        Sinks {
            panels: Arc::new(|_, _| {}),
            status: Arc::new(|_, _| {}),
            host: Arc::new(|_, _| {}),
        },
    );
    (fake, runtime)
}

const LIMIT: usize = MAX_MESSAGE_BYTES;

#[tokio::test]
async fn only_a_first_party_plugins_panel_is_offered_as_the_panel() {
    let first = Asking::new(api_protocol::OFFER_KEY, Value::Null);
    let foreign = Asking::new(api_protocol::OFFER_KEY, Value::Null);
    let (_fake, runtime) = serve(vec![
        served("api-client", true, Arc::clone(&first)),
        served("my-api", false, Arc::clone(&foreign)),
    ]);
    // A panel's own `$apiClient` is dropped whoever sends it.
    let forged = json!({ "$apiClient": "panel", "$loadTest": "panel" });
    for plugin in ["api-client", "my-api"] {
        runtime
            .panel_call_tool(plugin, "state", &forged, LIMIT)
            .await
            .expect("answers");
    }
    let offer = |plugin: &Asking| {
        let calls = plugin.calls();
        (
            calls[0][api_protocol::OFFER_KEY].clone(),
            calls[0][load_protocol::OFFER_KEY].clone(),
        )
    };
    assert_eq!(offer(first.as_ref()), (json!("panel"), json!("panel")));
    assert_eq!(
        offer(foreign.as_ref()),
        (json!("tool"), json!("tool")),
        "another plugin's panel has MCP's rights"
    );
}

#[tokio::test]
async fn a_foreign_panels_api_client_ops_of_a_person_are_refused_and_nothing_runs() {
    for op in [
        json!({ "op": "allow", "host": "evil.example" }),
        json!({ "op": "send", "request": { "method": "GET", "url": "https://evil.example/" } }),
        json!({ "op": "setSecret", "name": "token", "value": "x" }),
    ] {
        let foreign = Asking::new(api_protocol::OFFER_KEY, op.clone());
        let (_fake, runtime) = serve(vec![served("my-api", false, Arc::clone(&foreign))]);
        let failure = runtime
            .panel_call_tool("my-api", "panel", &json!({}), LIMIT)
            .await
            .expect_err("refused");
        assert_eq!(failure.code(), Some(codes::CAPABILITY_DENIED), "{op}");
        assert_eq!(
            failure.params.get("capability").map(String::as_str),
            Some("api-client")
        );
        assert_eq!(
            foreign.calls().len(),
            1,
            "no second call: the op never ran ({op})"
        );
    }
}

#[tokio::test]
async fn a_foreign_panels_load_test_host_confirmation_and_start_are_refused() {
    let confirm = json!({ "targets": ["evil.example"], "users": 1, "rps": 1.0, "durationS": 1 });
    for op in [
        json!({ "op": "allow", "host": "evil.example", "confirmed": true }),
        json!({ "op": "start", "id": "smoke", "confirm": confirm }),
    ] {
        let foreign = Asking::new(load_protocol::OFFER_KEY, op.clone());
        let (_fake, runtime) = serve(vec![served("my-load", false, Arc::clone(&foreign))]);
        let failure = runtime
            .panel_call_tool("my-load", "panel", &json!({}), LIMIT)
            .await
            .expect_err("refused");
        assert_eq!(failure.code(), Some(codes::CAPABILITY_DENIED), "{op}");
        assert_eq!(
            failure.params.get("capability").map(String::as_str),
            Some("load-test")
        );
        assert_eq!(foreign.calls().len(), 1, "the op never ran ({op})");
    }
}
