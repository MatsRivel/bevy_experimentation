use bevy::prelude::*;

pub const DEFAULT_SPACETIME_URI: &str = "http://127.0.0.1:3000";
pub const DEFAULT_SPACETIME_MODULE: &str = "islands";

#[derive(Resource, Clone, Debug)]
pub struct OnlineSettings {
    pub mode: OnlineMode,
    pub uri: String,
    pub module: String,
    pub player_name: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnlineMode {
    LocalOnly,
    Configured,
}

impl OnlineSettings {
    pub fn from_env() -> Self {
        let uri = std::env::var("ISLANDS_SPACETIME_URI")
            .unwrap_or_else(|_| DEFAULT_SPACETIME_URI.to_string());
        let module = std::env::var("ISLANDS_SPACETIME_MODULE")
            .unwrap_or_else(|_| DEFAULT_SPACETIME_MODULE.to_string());
        let player_name =
            std::env::var("ISLANDS_PLAYER_NAME").unwrap_or_else(|_| "Player".to_string());
        let requested_online = std::env::var("ISLANDS_ONLINE")
            .map(|value| matches!(value.as_str(), "1" | "true" | "TRUE" | "yes" | "YES"))
            .unwrap_or(false);
        let explicit_target = std::env::var("ISLANDS_SPACETIME_URI").is_ok()
            || std::env::var("ISLANDS_SPACETIME_MODULE").is_ok();

        Self {
            mode: if requested_online || explicit_target {
                OnlineMode::Configured
            } else {
                OnlineMode::LocalOnly
            },
            uri,
            module,
            player_name,
        }
    }

    pub fn is_enabled(&self) -> bool {
        self.mode == OnlineMode::Configured
    }
}

pub fn report_online_settings(settings: Res<OnlineSettings>) {
    if settings.is_enabled() {
        info!(
            "Online mode configured for module '{}' at '{}' as '{}'. Bindings are not connected yet.",
            settings.module, settings.uri, settings.player_name
        );
    } else {
        info!(
            "Online mode disabled. Running local-only; set ISLANDS_ONLINE=1 to use the SpacetimeDB target '{}'.",
            settings.uri
        );
    }
}
