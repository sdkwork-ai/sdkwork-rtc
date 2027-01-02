use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;
use std::sync::{Arc, RwLock};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RtcSecretResolverError {
    pub message: String,
}

impl RtcSecretResolverError {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl fmt::Display for RtcSecretResolverError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.message)
    }
}

impl Error for RtcSecretResolverError {}

pub trait RtcSecretResolver: Send + Sync {
    fn resolve_secret(&self, secret_ref: &str) -> Result<String, RtcSecretResolverError>;

    /// Resolves a secret reference bound to the calling tenant/organization
    /// scope. Runtime stores override this to prevent one tenant from reading
    /// another tenant's credential stored under the same static placeholder
    /// reference. Stateless resolvers (environment/maps) inherit the unscoped
    /// lookup.
    fn resolve_secret_scoped(
        &self,
        _tenant_id: &str,
        _organization_id: &str,
        secret_ref: &str,
    ) -> Result<String, RtcSecretResolverError> {
        self.resolve_secret(secret_ref)
    }
}

#[derive(Clone, Debug, Default)]
pub struct EnvRtcSecretResolver;

impl RtcSecretResolver for EnvRtcSecretResolver {
    fn resolve_secret(&self, secret_ref: &str) -> Result<String, RtcSecretResolverError> {
        let trimmed = secret_ref.trim();
        if trimmed.is_empty() {
            return Err(RtcSecretResolverError::new("secret ref must not be empty"));
        }

        if let Some(value) = trimmed.strip_prefix("plain:") {
            if !allows_plaintext_secret_refs() {
                return Err(RtcSecretResolverError::new(
                    "plain secret refs are disabled outside local development; use secret:// refs",
                ));
            }
            if value.trim().is_empty() {
                return Err(RtcSecretResolverError::new(
                    "plain secret ref must include a non-empty value",
                ));
            }
            return Ok(value.to_owned());
        }

        let env_key = secret_ref_to_env_key(trimmed);
        if let Ok(value) = std::env::var(&env_key) {
            let value = value.trim();
            if !value.is_empty() {
                return Ok(value.to_owned());
            }
        }

        Err(RtcSecretResolverError::new(format!(
            "unable to resolve secret ref {trimmed}; configure environment variable {env_key}"
        )))
    }
}

#[derive(Clone, Debug, Default)]
pub struct MapRtcSecretResolver {
    secrets: BTreeMap<String, String>,
}

impl MapRtcSecretResolver {
    pub fn new(secrets: BTreeMap<String, String>) -> Self {
        Self { secrets }
    }

    pub fn with_secret(mut self, secret_ref: impl Into<String>, value: impl Into<String>) -> Self {
        self.secrets.insert(secret_ref.into(), value.into());
        self
    }

    pub fn test_defaults() -> Self {
        let mut secrets = BTreeMap::new();
        for provider in [
            "acme",
            "backup",
            "volcengine",
            "tencent",
            "agora",
            "aliyun",
            "livekit",
        ] {
            secrets.insert(
                format!("secret://rtc/{provider}/webhook"),
                "sdkwork-rtc-webhook-test-secret".to_owned(),
            );
            secrets.insert(
                format!("secret://rtc/{provider}/credential"),
                format!("{provider}-credential-test-secret"),
            );
        }
        Self { secrets }
    }
}

impl RtcSecretResolver for MapRtcSecretResolver {
    fn resolve_secret(&self, secret_ref: &str) -> Result<String, RtcSecretResolverError> {
        let trimmed = secret_ref.trim();
        self.secrets.get(trimmed).cloned().ok_or_else(|| {
            RtcSecretResolverError::new(format!(
                "secret ref is not configured in map resolver: {trimmed}"
            ))
        })
    }
}

pub type SharedRtcSecretResolver = Arc<dyn RtcSecretResolver>;

/// Runtime secret store populated from sealed RTC provider credentials.
///
/// The store is consulted before the environment fallback, so an operator who
/// enters a provider secret in the admin console takes effect without a
/// redeploy. Sealed credentials are hydrated at startup and refreshed whenever
/// a credential is written or revoked.
#[derive(Clone, Debug, Default)]
pub struct RtcSecretStore {
    secrets: Arc<RwLock<BTreeMap<String, String>>>,
    fallback: EnvRtcSecretResolver,
}

impl RtcSecretStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// Inserts a process-global secret reference (legacy/testing surface).
    pub fn insert(&self, secret_ref: &str, value: &str) {
        let trimmed_ref = secret_ref.trim();
        let trimmed_value = value.trim();
        if trimmed_ref.is_empty() || trimmed_value.is_empty() {
            return;
        }
        if let Ok(mut secrets) = self.secrets.write() {
            secrets.insert(trimmed_ref.to_owned(), trimmed_value.to_owned());
        }
    }

    /// Inserts a secret reference bound to one tenant/organization scope.
    ///
    /// The scoped key is the only key consulted by runtime resolution. The
    /// unscoped mirror keeps the legacy introspection helper working without
    /// exposing the value through service credential resolution.
    pub fn insert_scoped(
        &self,
        tenant_id: &str,
        organization_id: &str,
        secret_ref: &str,
        value: &str,
    ) {
        let scoped_key = scoped_secret_key(tenant_id, organization_id, secret_ref);
        let trimmed_value = value.trim();
        if scoped_key.is_empty() || trimmed_value.is_empty() {
            return;
        }
        if let Ok(mut secrets) = self.secrets.write() {
            secrets.insert(scoped_key, trimmed_value.to_owned());
            secrets.insert(secret_ref.trim().to_owned(), trimmed_value.to_owned());
        }
    }

    pub fn remove(&self, secret_ref: &str) {
        if let Ok(mut secrets) = self.secrets.write() {
            secrets.remove(secret_ref.trim());
        }
    }

    pub fn remove_scoped(&self, tenant_id: &str, organization_id: &str, secret_ref: &str) {
        let scoped_key = scoped_secret_key(tenant_id, organization_id, secret_ref);
        if let Ok(mut secrets) = self.secrets.write() {
            secrets.remove(scoped_key.as_str());
            secrets.remove(secret_ref.trim());
        }
    }

    pub fn replace_all(&self, values: BTreeMap<String, String>) {
        if let Ok(mut secrets) = self.secrets.write() {
            *secrets = values;
        }
    }

    pub fn snapshot(&self) -> BTreeMap<String, String> {
        self.secrets
            .read()
            .map(|secrets| secrets.clone())
            .unwrap_or_default()
    }

    pub fn contains(&self, secret_ref: &str) -> bool {
        self.secrets
            .read()
            .map(|secrets| secrets.contains_key(secret_ref.trim()))
            .unwrap_or(false)
    }
}

impl RtcSecretResolver for RtcSecretStore {
    fn resolve_secret(&self, secret_ref: &str) -> Result<String, RtcSecretResolverError> {
        let trimmed = secret_ref.trim();
        if let Ok(secrets) = self.secrets.read() {
            if let Some(value) = secrets.get(trimmed) {
                if !value.trim().is_empty() {
                    return Ok(value.clone());
                }
            }
        }
        self.fallback.resolve_secret(trimmed)
    }

    fn resolve_secret_scoped(
        &self,
        tenant_id: &str,
        organization_id: &str,
        secret_ref: &str,
    ) -> Result<String, RtcSecretResolverError> {
        let trimmed = secret_ref.trim();
        let scoped_key = scoped_secret_key(tenant_id, organization_id, trimmed);
        if let Ok(secrets) = self.secrets.read() {
            if let Some(value) = secrets.get(scoped_key.as_str()) {
                if !value.trim().is_empty() {
                    return Ok(value.clone());
                }
            }
        }
        // Environment/plain fallback stays global by deployment design; never
        // consult the unscoped runtime map here so tenants cannot read each
        // other's stored credentials.
        self.fallback.resolve_secret(trimmed)
    }
}

fn scoped_secret_key(tenant_id: &str, organization_id: &str, secret_ref: &str) -> String {
    let trimmed_ref = secret_ref.trim();
    let tenant_id = tenant_id.trim();
    let organization_id = organization_id.trim();
    if trimmed_ref.is_empty() || tenant_id.is_empty() || organization_id.is_empty() {
        return String::new();
    }
    format!("scope:{tenant_id}:{organization_id}:{trimmed_ref}")
}

fn allows_plaintext_secret_refs() -> bool {
    let environment = std::env::var("SDKWORK_RTC_ENVIRONMENT")
        .or_else(|_| std::env::var("SDKWORK_ENVIRONMENT"))
        .unwrap_or_else(|_| "development".to_owned())
        .to_ascii_lowercase();
    matches!(
        environment.as_str(),
        "development" | "dev" | "local" | "test"
    )
}

fn secret_ref_to_env_key(secret_ref: &str) -> String {
    let normalized = secret_ref
        .trim()
        .trim_start_matches("secret://")
        .trim_start_matches("secrets://")
        .trim_start_matches("vault://")
        .trim_start_matches("kms://")
        .trim_start_matches("sm://")
        .replace(['/', '-', '.', ':'], "_")
        .to_ascii_uppercase();
    format!("SDKWORK_RTC_SECRET_{normalized}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scoped_secret_resolution_isolates_tenants_sharing_a_reference() {
        let store = RtcSecretStore::new();
        store.insert_scoped(
            "tenant-a",
            "org-1",
            "secret://rtc/volcengine/app-key",
            "a-secret",
        );
        store.insert_scoped(
            "tenant-b",
            "org-1",
            "secret://rtc/volcengine/app-key",
            "b-secret",
        );

        assert_eq!(
            store
                .resolve_secret_scoped("tenant-a", "org-1", "secret://rtc/volcengine/app-key")
                .expect("tenant a secret"),
            "a-secret"
        );
        assert_eq!(
            store
                .resolve_secret_scoped("tenant-b", "org-1", "secret://rtc/volcengine/app-key")
                .expect("tenant b secret"),
            "b-secret"
        );
        assert!(
            store
                .resolve_secret_scoped("tenant-c", "org-1", "secret://rtc/volcengine/app-key")
                .is_err(),
            "an unconfigured tenant must not inherit another tenant's stored secret"
        );

        store.remove_scoped("tenant-a", "org-1", "secret://rtc/volcengine/app-key");
        assert!(
            store
                .resolve_secret_scoped("tenant-a", "org-1", "secret://rtc/volcengine/app-key")
                .is_err()
        );
        assert_eq!(
            store
                .resolve_secret_scoped("tenant-b", "org-1", "secret://rtc/volcengine/app-key")
                .expect("tenant b remains intact"),
            "b-secret"
        );
    }
}
