//! Configuration from environment variables.

/// Environment variable with the address the server listens on.
pub const BIND_ADDR_VAR: &str = "BIND_ADDR";
/// Environment variable with the sqlx database URL.
pub const DATABASE_URL_VAR: &str = "DATABASE_URL";
/// Default listen address.
pub const DEFAULT_BIND_ADDR: &str = "127.0.0.1:3000";
/// Default database: a SQLite file in the working directory.
pub const DEFAULT_DATABASE_URL: &str = "sqlite://todo.db";

/// Settings of the server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppConfig {
    pub bind_addr: String,
    pub database_url: String,
}

impl AppConfig {
    /// Reads the settings with `lookup` (for example `std::env::var`);
    /// missing or empty values fall back to the defaults.
    pub fn from_lookup<F>(lookup: F) -> Self
    where
        F: Fn(&str) -> Option<String>,
    {
        let read = |name: &str, default: &str| {
            lookup(name)
                .filter(|value| !value.is_empty())
                .unwrap_or_else(|| default.to_owned())
        };
        Self {
            bind_addr: read(BIND_ADDR_VAR, DEFAULT_BIND_ADDR),
            database_url: read(DATABASE_URL_VAR, DEFAULT_DATABASE_URL),
        }
    }

    /// Reads the settings from the process environment.
    pub fn from_env() -> Self {
        Self::from_lookup(|name| std::env::var(name).ok())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_apply_when_nothing_is_set() {
        let config = AppConfig::from_lookup(|_| None);
        assert_eq!(config.bind_addr, "127.0.0.1:3000");
        assert_eq!(config.database_url, "sqlite://todo.db");
    }

    #[test]
    fn environment_values_override_the_defaults() {
        let config = AppConfig::from_lookup(|name| match name {
            "BIND_ADDR" => Some("0.0.0.0:8080".into()),
            "DATABASE_URL" => Some("sqlite:///data/todo.db".into()),
            _ => None,
        });
        assert_eq!(config.bind_addr, "0.0.0.0:8080");
        assert_eq!(config.database_url, "sqlite:///data/todo.db");
    }

    #[test]
    fn empty_values_fall_back_to_the_defaults() {
        let config = AppConfig::from_lookup(|_| Some(String::new()));
        assert_eq!(config, AppConfig::from_lookup(|_| None));
    }
}
