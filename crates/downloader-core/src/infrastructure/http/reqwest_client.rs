//! HttpClient 端口的 reqwest 实现。

use async_trait::async_trait;
use futures_util::stream::BoxStream;
use futures_util::StreamExt;
use reqwest::header::{CONTENT_DISPOSITION, CONTENT_LENGTH, RANGE};
use reqwest::{Client, StatusCode};

use crate::application::ports::{HttpClient, ResourceMeta};
use crate::infrastructure::error::CoreError;

/// 基于 reqwest 的 HTTP 客户端
pub struct ReqwestClient {
    client: Client,
}

impl ReqwestClient {
    pub fn new() -> Self {
        let client = Client::builder()
            .user_agent(concat!("DownloaderCore/", env!("CARGO_PKG_VERSION")))
            .pool_max_idle_per_host(16)
            .build()
            .expect("构建 HTTP 客户端失败");
        Self { client }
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
        let response = self
            .client
            .head(url)
            .send()
            .await
            .map_err(|e| CoreError::Http(e.to_string()))?;

        // 有些服务器不支持 HEAD，回退到带 Range 的 GET
        let response = if response.status() == StatusCode::METHOD_NOT_ALLOWED
            || response.status() == StatusCode::NOT_IMPLEMENTED
        {
            self.client
                .get(url)
                .header(RANGE, "bytes=0-0")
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

        let response = self
            .client
            .get(url)
            .header(RANGE, range_value)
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
    // 优先处理 filename*=UTF-8''xxx
    if let Some(pos) = header.find("filename*=UTF-8''") {
        let raw = &header[pos + "filename*=UTF-8''".len()..];
        let raw = raw.split(';').next().unwrap_or(raw).trim();
        let decoded = percent_decode(raw);
        if !decoded.is_empty() {
            return Some(decoded);
        }
    }
    // 其次处理 filename="xxx" 或 filename=xxx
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

/// 简单的百分号解码（UTF-8）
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
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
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
}
