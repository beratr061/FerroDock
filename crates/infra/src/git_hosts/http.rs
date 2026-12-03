use std::time::Duration;

use ferrodock_core::{AppError, AppResult, ErrorKind};
use reqwest::header::{ACCEPT, AUTHORIZATION, CONTENT_TYPE, HeaderMap, HeaderValue, LINK};
use reqwest::redirect::Policy;
use reqwest::{Client, Method, Response};
use serde_json::Value;

const TIMEOUT: Duration = Duration::from_secs(20);
const MAX_RESPONSE_BYTES: usize = 8 * 1024 * 1024;
const MAX_PAGES: usize = 20;

#[derive(Debug, Clone)]
pub struct GitHosts {
    http: Client,
}

pub(super) struct Page {
    pub body: Value,
    pub has_next: bool,
}

fn unreachable(error: reqwest::Error) -> AppError {
    AppError::new(ErrorKind::Unavailable, "GIT_HOST_UNREACHABLE").with_source(error.without_url())
}

fn refused(status: u16) -> AppError {
    match status {
        401 => AppError::validation("GIT_HOST_UNAUTHORIZED"),
        403 => AppError::validation("GIT_HOST_FORBIDDEN"),
        404 => AppError::validation("GIT_HOST_NOT_FOUND"),
        500.. => {
            AppError::new(ErrorKind::Unavailable, "GIT_HOST_REJECTED").with_param("status", status)
        }
        _ => AppError::validation("GIT_HOST_REJECTED").with_param("status", status),
    }
}

async fn limited_body(mut response: Response) -> AppResult<Value> {
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(unreachable)? {
        if body.len() + chunk.len() > MAX_RESPONSE_BYTES {
            return Err(AppError::validation("GIT_HOST_RESPONSE_INVALID"));
        }
        body.extend_from_slice(&chunk);
    }
    if body.is_empty() {
        return Ok(Value::Null);
    }
    serde_json::from_slice(&body).map_err(|_| AppError::validation("GIT_HOST_RESPONSE_INVALID"))
}

fn has_next(headers: &HeaderMap) -> bool {
    headers
        .get_all(LINK)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .any(|value| value.contains("rel=\"next\""))
}

fn authorization(token: &str) -> AppResult<HeaderValue> {
    let mut value = HeaderValue::from_str(&format!("Bearer {token}"))
        .map_err(|_| AppError::validation("GIT_CONNECTION_TOKEN_INVALID"))?;
    value.set_sensitive(true);
    Ok(value)
}

impl GitHosts {
    pub fn new(user_agent: &str) -> AppResult<Self> {
        let _ = rustls::crypto::ring::default_provider().install_default();
        let http = Client::builder()
            .timeout(TIMEOUT)
            .user_agent(user_agent)
            .redirect(Policy::none())
            .build()
            .map_err(AppError::internal)?;
        Ok(Self { http })
    }

    pub(super) async fn page(
        &self,
        method: Method,
        url: &str,
        token: Option<&str>,
        body: Option<&Value>,
    ) -> AppResult<Page> {
        let mut request = self
            .http
            .request(method, url)
            .header(ACCEPT, "application/json");
        if let Some(token) = token {
            request = request.header(AUTHORIZATION, authorization(token)?);
        }
        if let Some(body) = body {
            request = request
                .header(CONTENT_TYPE, "application/json")
                .body(body.to_string());
        }
        let response = request.send().await.map_err(unreachable)?;
        let status = response.status();
        if !status.is_success() {
            return Err(refused(status.as_u16()));
        }
        Ok(Page {
            has_next: has_next(response.headers()),
            body: limited_body(response).await?,
        })
    }

    pub(super) async fn get(&self, url: &str, token: &str) -> AppResult<Value> {
        self.page(Method::GET, url, Some(token), None)
            .await
            .map(|page| page.body)
    }

    pub(super) async fn send(
        &self,
        method: Method,
        url: &str,
        token: &str,
        body: &Value,
    ) -> AppResult<Value> {
        self.page(method, url, Some(token), Some(body))
            .await
            .map(|page| page.body)
    }

    pub(super) async fn all(
        &self,
        url: &str,
        token: &str,
        items_at: &str,
    ) -> AppResult<Vec<Value>> {
        let separator = if url.contains('?') { '&' } else { '?' };
        let mut items = Vec::new();
        for number in 1..=MAX_PAGES {
            let address = format!("{url}{separator}page={number}");
            let page = self.page(Method::GET, &address, Some(token), None).await?;
            let listed = page.body.pointer(items_at).and_then(Value::as_array);
            items.extend(listed.into_iter().flatten().cloned());
            if !page.has_next {
                break;
            }
        }
        Ok(items)
    }
}
