//! The person's levels of the endpoint rules (`checks.rules.network-panel.<rule>`, RB-091-06,
//! RB-096-06): the one `plugin_util::levels` (RB-100-44). The command `endpoints_check`, the MCP
//! tools and the panel give each finding the severity the findings run gives it, a rule turned
//! off not at all.

pub use plugin_util::levels::*;
