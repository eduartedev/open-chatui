use std::net::IpAddr;

/// LLM discovery is limited to loopback / private networks (local install).
pub fn ensure_local_llm_base_url(base_url: &str) -> Result<(), String> {
    let trimmed = base_url.trim();
    if trimmed.is_empty() {
        return Err("Base URL is required.".into());
    }

    let url = url::Url::parse(trimmed).map_err(|_| "Base URL is not valid.".to_string())?;

    match url.scheme() {
        "http" | "https" => {}
        _ => return Err("Only http and https base URLs are allowed.".into()),
    }

    let Some(host) = url.host_str() else {
        return Err("Base URL must include a host.".into());
    };

    let host_lower = host.to_ascii_lowercase();
    if host_lower == "localhost" || host_lower.ends_with(".localhost") {
        return Ok(());
    }

    if let Ok(ip) = host.parse::<IpAddr>() {
        if ip.is_loopback() || is_private_or_link_local(ip) {
            return Ok(());
        }
    }

    Err("Only local or private-network LLM URLs are allowed.".into())
}

#[cfg(test)]
mod tests {
    use super::ensure_local_llm_base_url;

    #[test]
    fn allows_loopback_http() {
        assert!(ensure_local_llm_base_url("http://127.0.0.1:11434").is_ok());
    }

    #[test]
    fn rejects_public_https_hosts() {
        assert!(ensure_local_llm_base_url("https://api.openai.com/v1").is_err());
    }
}

fn is_private_or_link_local(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => v4.is_private() || v4.is_link_local(),
        IpAddr::V6(v6) => v6.is_unique_local() || v6.is_unicast_link_local(),
    }
}
