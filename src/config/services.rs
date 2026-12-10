use laravel::config::Section;

/// Proxies whose `X-Forwarded-*` headers are trusted. The default covers loopback and private
/// networks, which includes the Docker Compose network Caddy runs on...
#[derive(Debug, Clone, Section)]
pub struct Proxy {
    #[env("TRUSTED_PROXIES", separator = ",")]
    pub trusted: Option<Vec<String>>,
    #[env("TRUSTED_HOSTS", separator = ",")]
    pub hosts: Option<Vec<String>>,
}

impl Proxy {
    pub const DEFAULT_TRUSTED: [&str; 6] = [
        "127.0.0.1",
        "::1",
        "10.0.0.0/8",
        "172.16.0.0/12",
        "192.168.0.0/16",
        "fc00::/7",
    ];

    pub fn trusted_proxies(&self) -> Vec<String> {
        self.trusted
            .clone()
            .unwrap_or_else(|| Self::DEFAULT_TRUSTED.map(str::to_owned).to_vec())
            .into_iter()
            .map(|proxy| proxy.trim().to_owned())
            .filter(|proxy| !proxy.is_empty())
            .collect()
    }
}

#[derive(Debug, Clone, Section)]
pub struct Google {
    #[env("GOOGLE_CLIENT_ID")]
    pub client_id: Option<String>,
    #[env("GOOGLE_CLIENT_SECRET")]
    pub client_secret: Option<String>,
    #[env("GOOGLE_REDIRECT_URI")]
    pub redirect_uri: Option<String>,
}

#[derive(Debug, Clone, Section)]
pub struct Microsoft {
    #[env("MICROSOFT_CLIENT_ID")]
    pub client_id: Option<String>,
    #[env("MICROSOFT_CLIENT_SECRET")]
    pub client_secret: Option<String>,
    #[env("MICROSOFT_REDIRECT_URI")]
    pub redirect_uri: Option<String>,
    #[env("MICROSOFT_TENANT")]
    pub tenant: Option<String>,
}
