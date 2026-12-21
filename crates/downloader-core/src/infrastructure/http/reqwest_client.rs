//! HttpClient 端口的 reqwest 实现。
//!
//! 支持运行时动态更新代理 / User-Agent / Referer，配置变更无需重启。

use std::sync::RwLock;

use async_trait::async_trait;
use futures_util::stream::BoxStream;
use futures_util::StreamExt;
use reqwest::header::{CONTENT_DISPOSITION, CONTENT_LENGTH, RANGE, REFERER};
use reqwest::{Client, Proxy, StatusCode};

use crate::application::ports::{HttpClient, ResourceMeta};
use crate::infrastructure::error::CoreError;

const DEFAULT_UA: &str = concat!("DownloaderCore/", env!("CARGO_PKG_VERSION"));

/// 基于 reqwest 的 HTTP 客户端
pub struct ReqwestClient {
    /// 可重建的客户端（代理变更时替换）
    client: RwLock<Client>,
    /// 当前代理字符串
    proxy: RwLock<String>,
    /// 自定义 User-Agent（空表示默认）
    user_agent: RwLock<String>,
    /// 自定义 Referer（空表示不设置）
    referer: RwLock<String>,
}

impl ReqwestClient {
    pub fn new() -> Self {
        Self {
            client: RwLock::new(Self::build_client("", DEFAULT_UA)),
            proxy: RwLock::new(String::new()),
            user_agent: RwLock::new(String::new()),
            referer: RwLock::new(String::new()),
        }
    }

    fn build_client(proxy: &str, user_agent: &str) -> Client {
        let mut builder = Client::builder()
            .user_agent(if user_agent.is_empty() { DEFAULT_UA } else { user_agent })
            .pool_max_idle_per_host(16);
        if !proxy.trim().is_empty() {
            if let Ok(p) = Proxy::all(proxy.trim()) {
                builder = builder.proxy(p);
            }
        }
        builder.build().expect("构建 HTTP 客户端失败")
    }

    /// 动态更新代理 / UA / Referer。
    /// 代理变更会重建 Client；UA 同样重建；Referer 每次请求读取。
    pub fn configure(&self, proxy: &str, user_agent: &str, referer: &str) {
        let proxy = proxy.trim().to_string();
        let user_agent = user_agent.trim().to_string();
        {
            let cur_proxy = self.proxy.read().map(|s| s.clone()).unwrap_or_default();
            let cur_ua = self.user_agent.read().map(|s| s.clone()).unwrap_or_default();
            if cur_proxy != proxy || cur_ua != user_agent {
                let client = Self::build_client(&proxy, &user_agent);
                if let Ok(mut c) = self.client.write() {
                    *c = client;
                }
                if let Ok(mut p) = self.proxy.write() {
                    *p = proxy;
                }
                if let Ok(mut u) = self.user_agent.write() {
                    *u = user_agent;
                }
            }
        }
        if let Ok(mut r) = self.referer.write() {
            *r = referer.trim().to_string();
        }
    }

    fn client(&self) -> Client {
        self.client.read().map(|c| c.clone()).unwrap_or_else(|_| Self::build_client("", DEFAULT_UA))
    }

    fn referer(&self) -> String {
        self.referer.read().map(|s| s.clone()).unwrap_or_default()
    }

    /// 给请求附加 Referer（若设置）
    fn apply_referer(&self, builder: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        let referer = self.referer();
        if referer.is_empty() {
            builder
        } else {
            builder.header(REFERER, referer)
        }
    }
}

impl Default for ReqwestClient {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl HttpClient for ReqwestClient {
    async fn probe(&self, url: &str) -> Result<ResourceMeta, CoreError> {
        let client = self.client();
        let response = self
            .apply_referer(client.head(url))
            .send()
            .await
            .map_err(|e| CoreError::Http(e.to_string()))?;

        // 有些服务器不支持 HEAD，回退到带 Range 的 GET
        let response = if response.status() == StatusCode::METHOD_NOT_ALLOWED
            || response.status() == StatusCode::NOT_IMPLEMENTED
        {
            self.apply_referer(client.get(url).header(RANGE, "bytes=0-0"))
                .send()
                .await
                .map_err(|e| CoreError::Http(e.to_string()))?
        } else {
            response
        };

        let total_size = response
            .headers()
            .get(CONTENT_LENGTH)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.parse::<u64>().ok());

        let supports_range = response
            .headers()
            .get("accept-ranges")
            .and_then(|v| v.to_str().ok())
            .map(|v| v.contains("bytes"))
            .unwrap_or(false)
            || response.status() == StatusCode::PARTIAL_CONTENT;

        let suggested_name = response
            .headers()
            .get(CONTENT_DISPOSITION)
            .and_then(|v| v.to_str().ok())
            .and_then(parse_filename);

        Ok(ResourceMeta {
            total_size,
            supports_range,
            suggested_name,
        })
    }

    async fn stream_range(
        &self,
        url: &str,
        start: u64,
        end: u64,
    ) -> Result<BoxStream<'static, Result<bytes::Bytes, CoreError>>, CoreError> {
        let range_value = if end == u64::MAX {
            format!("bytes={}-", start)
        } else {
            format!("bytes={}-{}", start, end)
        };

        let client = self.client();
        let builder = client.get(url).header(RANGE, range_value);
        let response = self
            .apply_referer(builder)
            .send()
            .await
            .map_err(|e| CoreError::Http(e.to_string()))?;

        if !response.status().is_success() {
            return Err(CoreError::Http(format!(
                "HTTP 状态码 {}",
                response.status()
            )));
        }

        let stream = response
            .bytes_stream()
            .map(|chunk| chunk.map_err(|e| CoreError::Http(e.to_string())));

        Ok(Box::pin(stream))
    }
}

/// 从 Content-Disposition 中解析文件名
fn parse_filename(header: &str) -> Option<String> {
    if let Some(pos) = header.find("filename*=UTF-8''") {
        let raw = &header[pos + "filename*=UTF-8''".len()..];
        let raw = raw.split(';').next().unwrap_or(raw).trim();
        let decoded = percent_decode(raw);
        if !decoded.is_empty() {
            return Some(decoded);
        }
    }
    if let Some(pos) = header.find("filename=") {
        let raw = &header[pos + "filename=".len()..];
        let raw = raw
            .split(';')
            .next()
            .unwrap_or(raw)
            .trim()
            .trim_matches('"');
        if !raw.is_empty() {
            return Some(raw.to_string());
        }
    }
    None
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut result = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(h), Some(l)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                result.push(h * 16 + l);
                i += 3;
                continue;
            }
        }
        result.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&result).into_owned()
}

fn hex_val(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte as u8 - b'a' + 10),
        b'A'..=b'F' => Some(byte as u8 - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_filename_quoted() {
        assert_eq!(
            parse_filename("attachment; filename=\"report.pdf\""),
            Some("report.pdf".to_string())
        );
    }

    #[test]
    fn parse_filename_utf8() {
        assert_eq!(
            parse_filename("attachment; filename*=UTF-8''%E6%8A%A5%E5%91%8A.pdf"),
            Some("报告.pdf".to_string())
        );
    }

    #[test]
    fn configure_accepts_empty_proxy() {
        let client = ReqwestClient::new();
        client.configure("", "", "");
        assert!(client.proxy.read().unwrap().is_empty());
    }
}
