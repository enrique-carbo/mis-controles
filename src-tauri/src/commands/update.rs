use std::sync::Arc;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Runtime};
use tauri_plugin_opener::OpenerExt;

use crate::error::CommandError;

const RELEASES_API_URL: &str =
    "https://api.github.com/repos/enrique-carbo/mis-controles/releases/latest";
const RELEASE_URL_PREFIX: &str = "https://github.com/enrique-carbo/mis-controles/releases/";

#[derive(Debug, Deserialize)]
struct GithubRelease {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    draft: bool,
    published_at: Option<String>,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCheckResult {
    pub current_version: String,
    pub latest_version: String,
    pub update_available: bool,
    pub release_url: Option<String>,
    pub published_at: Option<String>,
}

fn update_error(message: impl Into<String>) -> CommandError {
    CommandError::new("update_error", message.into())
}

fn parse_version(value: &str) -> Result<semver::Version, CommandError> {
    let trimmed = value.trim().trim_start_matches(['v', 'V']);
    semver::Version::parse(trimmed)
        .map_err(|_| update_error(format!("versión inválida: {value}")))
}

fn evaluate_release(
    current_version: &str,
    release: &GithubRelease,
) -> Result<UpdateCheckResult, CommandError> {
    let current = parse_version(current_version)?;
    let latest = parse_version(&release.tag_name)?;
    let update_available =
        !release.prerelease && !release.draft && latest > current;
    Ok(UpdateCheckResult {
        current_version: current.to_string(),
        latest_version: latest.to_string(),
        update_available,
        release_url: update_available.then(|| release.html_url.clone()),
        published_at: update_available
            .then(|| release.published_at.clone())
            .flatten(),
    })
}

fn tls_config() -> Result<rustls::ClientConfig, CommandError> {
    let mut roots = rustls::RootCertStore::empty();
    roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    #[allow(deprecated)]
    let provider = rustls::crypto::ring::default_provider();
    let config = rustls::ClientConfig::builder_with_provider(Arc::new(provider))
    .with_safe_default_protocol_versions()
    .map_err(|error| update_error(error.to_string()))?
    .with_root_certificates(roots)
    .with_no_client_auth();
    Ok(config)
}

#[tauri::command]
pub async fn check_update<R: Runtime>(
    app: AppHandle<R>,
) -> Result<UpdateCheckResult, CommandError> {
    let current_version = app.package_info().version.to_string();
    let client = reqwest::Client::builder()
        .use_preconfigured_tls(tls_config()?)
        .timeout(Duration::from_secs(10))
        .user_agent(format!("MisControles/{current_version}"))
        .build()
        .map_err(|error| update_error(error.to_string()))?;
    let response = client
        .get(RELEASES_API_URL)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|_| update_error("no se pudo consultar GitHub"))?;
    if !response.status().is_success() {
        return Err(update_error(format!(
            "GitHub respondió {}",
            response.status().as_u16()
        )));
    }
    let release: GithubRelease = response
        .json()
        .await
        .map_err(|_| update_error("respuesta de GitHub inválida"))?;
    evaluate_release(&current_version, &release)
}

fn validate_release_url(url: &str) -> Result<(), CommandError> {
    if !url.starts_with(RELEASE_URL_PREFIX) {
        return Err(update_error("URL de release inválida"));
    }
    Ok(())
}

#[tauri::command]
pub fn open_release_page<R: Runtime>(
    app: AppHandle<R>,
    url: String,
) -> Result<(), CommandError> {
    validate_release_url(&url)?;
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|error| update_error(error.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(tag: &str, prerelease: bool) -> GithubRelease {
        GithubRelease {
            tag_name: tag.into(),
            html_url: format!("https://github.com/enrique-carbo/mis-controles/releases/tag/{tag}"),
            prerelease,
            draft: false,
            published_at: Some("2026-12-28T10:00:00Z".into()),
        }
    }

    #[test]
    fn detects_newer_stable_release() {
        let result = evaluate_release("0.1.0", &release("v0.2.0", false)).unwrap();
        assert!(result.update_available);
        assert_eq!(result.current_version, "0.1.0");
        assert_eq!(result.latest_version, "0.2.0");
        assert!(result.release_url.is_some());
    }

    #[test]
    fn reports_up_to_date_when_same_or_older() {
        let same = evaluate_release("0.1.0", &release("v0.1.0", false)).unwrap();
        assert!(!same.update_available);
        assert!(same.release_url.is_none());

        let older = evaluate_release("0.2.0", &release("v0.1.9", false)).unwrap();
        assert!(!older.update_available);
    }

    #[test]
    fn ignores_prereleases_and_rejects_invalid_tags() {
        let pre = evaluate_release("0.1.0", &release("v0.2.0-alpha.1", true)).unwrap();
        assert!(!pre.update_available);

        let invalid = evaluate_release("0.1.0", &release("latest", false));
        assert!(invalid.is_err());
    }

    #[test]
    fn only_allows_project_release_urls() {
        assert!(validate_release_url(
            "https://github.com/enrique-carbo/mis-controles/releases/tag/v0.2.0"
        )
        .is_ok());
        assert!(validate_release_url("https://example.com/otro").is_err());
    }
}
