//! The fake's project files inside one change ([`ConfigFiles`]).

use serde_json::Value;

use super::FakeBackend;
use crate::backend::{ConfigFiles, ConfigScope, ToolFailure};

impl ConfigFiles for FakeBackend {
    fn read(&self, scope: ConfigScope) -> Result<Value, ToolFailure> {
        // A `null` document stands for no project open or an unreadable file.
        match self.document(scope) {
            Value::Null => Err(ToolFailure::new(
                "settings.rejected.no_project",
                "no project",
            )),
            document => Ok(document),
        }
    }

    fn write(&self, scope: ConfigScope, document: &Value) -> Result<(), ToolFailure> {
        // The app runs `rb_config::check`; the fake refuses a negative width the same way.
        let negative = document["breakpoints"].as_array().is_some_and(|list| {
            list.iter()
                .any(|b| b["width"].as_i64().is_some_and(|w| w < 0))
        });
        if negative {
            return Err(ToolFailure::new(
                "config.error.invalid",
                "the config does not validate",
            ));
        }
        self.set_document(scope, document.clone());
        Ok(())
    }
}
