use crate::protocol::{DiscoveryPacket, InputRequest, InputResponse, PeerDevice};
use std::time::Duration;

#[derive(Clone)]
pub struct ProxyClient {
    http: reqwest::Client,
}

impl ProxyClient {
    pub fn new() -> Self {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(4))
            .build()
            .expect("failed to build reqwest client");
        Self { http }
    }

    pub async fn send_input(
        &self,
        peer: &PeerDevice,
        req: &InputRequest,
    ) -> Result<InputResponse, String> {
        let url = format!("http://{}:{}/api/v1/input", peer.ip, peer.http_port);
        let resp = self
            .http
            .post(&url)
            .json(req)
            .send()
            .await
            .map_err(|e| format!("无法连接到 {} ({}): {}", peer.device_name, url, e))?;

        let status = resp.status();
        let body: InputResponse = resp
            .json()
            .await
            .map_err(|e| format!("解析响应失败 (HTTP {}): {}", status, e))?;

        if !body.ok {
            return Err(body
                .error_message
                .unwrap_or_else(|| "目标设备注入失败".to_string()));
        }

        Ok(body)
    }

    pub async fn probe_peer(&self, ip: &str, port: u16) -> Result<DiscoveryPacket, String> {
        let url = format!("http://{}:{}/api/v1/status", ip, port);
        let resp = self
            .http
            .get(&url)
            .send()
            .await
            .map_err(|e| format!("无法连接到 {}: {}", url, e))?;

        if !resp.status().is_success() {
            return Err(format!("目标返回异常状态: HTTP {}", resp.status()));
        }

        resp.json::<DiscoveryPacket>()
            .await
            .map_err(|e| format!("解析设备状态失败: {}", e))
    }
}
