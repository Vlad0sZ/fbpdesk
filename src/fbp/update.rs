use hbb_common::{bail, ResultType};

use crate::common::{display_version_from_release_id, url_has_explicit_port};

#[derive(serde::Deserialize)]
struct Release {
    url: String,
    version: String,
}

fn available_release(bytes: &[u8], current_version: &str) -> ResultType<Option<Release>> {
    let mut release: Release = serde_json::from_slice(bytes)?;
    let url = url::Url::parse(&release.url)?;
    if url.scheme() != "https"
        || url.host_str() != Some("storage.1c-fbp.ru")
        || url_has_explicit_port(&release.url)
        || !url.username().is_empty()
        || url.password().is_some()
        || url.fragment().is_some()
        || url.path() == "/"
    {
        bail!("Update URL is not an FBPDesk storage HTTPS download URL");
    }
    release.version = display_version_from_release_id(&release.version)?;
    let parts = |version: &str| {
        version
            .split('.')
            .map(str::parse::<u16>)
            .collect::<Result<Vec<_>, _>>()
    };
    Ok((parts(&release.version)? > parts(current_version)?).then_some(release))
}

#[cfg(all(feature = "flutter", any(target_os = "windows", target_os = "linux")))]
pub(crate) use desktop::{check_on_startup, is_client, latest_version};

#[cfg(all(feature = "flutter", any(target_os = "windows", target_os = "linux")))]
mod desktop {
    use std::sync::Mutex;

    use base::config::keys::OPTION_ENABLE_CHECK_UPDATE;
    use hbb_common::{
        bail,
        config::{option2bool, LocalConfig},
        log,
        tls::{get_cached_tls_type, upsert_tls_cache, TlsType},
        ResultType,
    };
    use reqwest::StatusCode;
    use serde_json::json;

    use super::{available_release, Release};
    use crate::{
        common::get_app_name,
        flutter::{push_global_event, APP_TYPE_MAIN},
        hbbs_http::create_http_client,
    };

    const UPDATE_API_URL: &str = "https://api.fbpdesk.ru/api/download/version/latest";
    static LATEST_VERSION: Mutex<String> = Mutex::new(String::new());

    pub(crate) fn is_client() -> bool {
        get_app_name() == "FBPDesk"
    }

    pub(crate) fn latest_version() -> String {
        LATEST_VERSION.lock().unwrap().clone()
    }

    pub(crate) fn check_on_startup() -> bool {
        if !is_client() {
            return false;
        }
        let option = LocalConfig::get_option(OPTION_ENABLE_CHECK_UPDATE);
        if option2bool(OPTION_ENABLE_CHECK_UPDATE, &option) {
            std::thread::spawn(|| match request_release() {
                Ok(Some(release)) => {
                    *LATEST_VERSION.lock().unwrap() = release.version;
                    let event = json!({"name": "check_software_update_finish", "url": release.url});
                    let _ = push_global_event(APP_TYPE_MAIN, event.to_string());
                }
                Ok(None) => LATEST_VERSION.lock().unwrap().clear(),
                Err(err) => {
                    LATEST_VERSION.lock().unwrap().clear();
                    log::warn!("FBPDesk update check failed: {err}");
                }
            });
        }
        true
    }

    fn request_release() -> ResultType<Option<Release>> {
        let request = json!({
            "os": std::env::consts::OS,
            "arch": std::env::consts::ARCH,
            "version": crate::VERSION,
        });
        let send = |tls_type| {
            create_http_client(tls_type, false)
                .post(UPDATE_API_URL)
                .json(&request)
                .send()
        };
        let cached_tls = get_cached_tls_type(UPDATE_API_URL);
        let tls_type = cached_tls.unwrap_or(TlsType::Rustls);
        let (response, used_tls) = match send(tls_type) {
            Err(err) if cached_tls.is_none() && err.is_request() => {
                (send(TlsType::NativeTls)?, TlsType::NativeTls)
            }
            result => (result?, tls_type),
        };
        upsert_tls_cache(UPDATE_API_URL, used_tls, false);
        let status = response.status();
        if status == StatusCode::NO_CONTENT {
            return Ok(None);
        }
        if !status.is_success() {
            bail!("Software update check failed with HTTP status: {status}");
        }
        available_release(&response.bytes()?, crate::VERSION)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn offers_only_a_newer_release_from_storage() {
        let url = "https://storage.1c-fbp.ru/fbpdesk-files/1.5.10/setup.exe";
        let response = json!({"version": "1.5.10", "url": url}).to_string();
        let release = available_release(response.as_bytes(), "1.5.9")
            .unwrap()
            .unwrap();
        assert_eq!(release.url, url);
        assert_eq!(release.version, "1.5.10");
        assert!(available_release(response.as_bytes(), "1.5.10")
            .unwrap()
            .is_none());
        assert!(available_release(response.as_bytes(), "1.6.0")
            .unwrap()
            .is_none());
    }

    #[test]
    fn rejects_downloads_outside_the_https_storage_host() {
        for url in [
            "http://storage.1c-fbp.ru/fbpdesk-files/setup.exe",
            "https://storage.1c-fbp.ru.example.com/setup.exe",
        ] {
            let response = json!({"version": "1.5.10", "url": url}).to_string();
            assert!(available_release(response.as_bytes(), "1.5.9").is_err());
        }
    }
}
