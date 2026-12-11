//! RB-090-37: the component's verdict on its page scripts (`$pages`) and its posts reach the
//! pages; the verdict never reaches the page or the panel.

use rb_plugin_host::{PageScriptSource, world_name};
use serde_json::json;

use super::*;
use crate::cdp::fake::FakeBrowser;
use crate::test_support::until;

/// A component whose page requests answer `page` and whose commands answer `command`.
struct Overlay {
    page: Value,
    command: Value,
}

#[async_trait]
impl Component for Overlay {
    async fn page_message(&self, _view: u32, _message: &Value) -> Result<String, Failure> {
        Ok(self.page.to_string())
    }

    async fn run_command(&self, _command: &str, _args: &str) -> Result<String, Failure> {
        Ok(self.command.to_string())
    }

    async fn call_tool(&self, _tool: &str, _args: &str) -> Result<String, Failure> {
        Ok(self.command.to_string())
    }
}

fn setup(page: Value, command: Value) -> (Arc<FakeBrowser>, Arc<PluginRuntime>) {
    let (fake, router) = FakeBrowser::connect();
    let plugin = Plugin {
        id: "hello".to_owned(),
        source: PluginSource::Bundled,
        first_party: true,
        component: Arc::new(Overlay { page, command }),
        bridge: Some(Arc::new(PageBridge {
            plugin_id: "hello".to_owned(),
            world: world_name("hello"),
            binding: "__rbp_hello".to_owned(),
            receiver: "__rbr_hello".to_owned(),
            scripts: vec![PageScriptSource {
                run_at: "document-start".to_owned(),
                path: "page/a.js".to_owned(),
                text: "1;".to_owned(),
            }],
        })),
        console: false,
        network: false,
        status: false,
    };
    let runtime = PluginRuntime::new(
        vec![plugin],
        router,
        Handle::current(),
        Sinks {
            panels: Arc::new(|_, _| {}),
            status: Arc::new(|_, _| {}),
            host: Arc::new(|_, _| {}),
        },
    );
    runtime.set_enabled(&BTreeSet::new(), true);
    (fake, runtime)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_hello_saying_not_needed_takes_the_scripts_out_and_the_page_never_sees_the_verdict() {
    let (fake, runtime) = setup(
        json!({ "state": { "on": false }, "$pages": false }),
        json!({}),
    );
    runtime.pages().attach(ViewId(1), "S1").await;
    assert_eq!(fake.sent("Page.addScriptToEvaluateOnNewDocument").len(), 1);

    let answer = runtime
        .request("hello", ViewId(1), json!({ "type": "hello" }))
        .await
        .expect("answers");
    assert_eq!(answer, json!({ "state": { "on": false } }));
    assert!(runtime.pages().plugins().is_empty());
    until(|| {
        !fake
            .sent("Page.removeScriptToEvaluateOnNewDocument")
            .is_empty()
    })
    .await;
    runtime.pages().attach(ViewId(2), "S2").await;
    assert_eq!(
        fake.sent("Page.addScriptToEvaluateOnNewDocument").len(),
        1,
        "a new view gets nothing"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_commands_post_to_the_pages_brings_the_scripts_back_and_the_answer_keeps_its_body() {
    let (fake, runtime) = setup(
        json!({ "$pages": false }),
        json!({ "done": true, "$post": [{ "target": "all", "message": "show" }] }),
    );
    runtime.pages().attach(ViewId(1), "S1").await;
    runtime
        .request("hello", ViewId(1), json!({ "type": "hello" }))
        .await
        .expect("answers");
    assert!(runtime.pages().plugins().is_empty());
    // The take-out runs on the pages queue; a command answered before it ran finds the scripts
    // still in and leaves them (one injection, public CI of 0.9.26). Wait for it, so the post
    // has something to bring back.
    until(|| fake.sent("Page.removeScriptToEvaluateOnNewDocument").len() == 1).await;

    let value = runtime
        .run_command("hello", "show", &json!({}))
        .await
        .expect("answers");
    assert_eq!(value, json!({ "done": true }));
    assert_eq!(runtime.pages().plugins().len(), 1);
    until(|| fake.sent("Page.addScriptToEvaluateOnNewDocument").len() == 2).await;
}
