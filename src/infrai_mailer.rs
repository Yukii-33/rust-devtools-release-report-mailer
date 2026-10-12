use std::{env, fmt, time::Duration};

use base64::{engine::general_purpose::STANDARD, Engine};
use reqwest::{header::RETRY_AFTER, Client, StatusCode};
use serde::{Deserialize, Serialize};
use tokio::time::sleep;

use crate::release_report::{
    generate_pdf, render_summary, report_decision, BuildEvent, DeliveryReceipt, ReportDecision,
};

const BASE_URL: &str = "https://api.infrai.cc";
const MAX_ATTEMPTS: u32 = 4;

#[derive(Debug)]
pub enum MailError {
    MissingApiKey,
    Transport(reqwest::Error),
    Decode(reqwest::Error),
    Api {
        status: u16,
        code: String,
        message: String,
    },
    Server {
        status: u16,
    },
}

impl fmt::Display for MailError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingApiKey => write!(f, "INFRAI_API_KEY is required"),
            Self::Transport(error) => write!(f, "request transport error: {error}"),
            Self::Decode(error) => write!(f, "response decode error: {error}"),
            Self::Api {
                status,
                code,
                message,
            } => {
                write!(f, "mail request rejected ({status}, {code}): {message}")
            }
            Self::Server { status } => write!(f, "mail service returned HTTP {status}"),
        }
    }
}

impl std::error::Error for MailError {}

#[derive(Debug)]
pub enum DispatchError {
    Skipped(&'static str),
    Mail(MailError),
}

impl fmt::Display for DispatchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Skipped(reason) => write!(f, "report skipped: {reason}"),
            Self::Mail(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for DispatchError {}

#[derive(Serialize)]
struct SendEmail<'a> {
    to: &'a str,
    subject: String,
    html: String,
}

#[derive(Deserialize)]
struct Envelope<T> {
    ok: bool,
    data: Option<T>,
    error: Option<ApiError>,
    #[allow(dead_code)]
    metadata: Option<serde_json::Value>,
}

#[derive(Deserialize)]
struct ApiError {
    code: Option<String>,
    message: Option<String>,
    hint: Option<String>,
}

#[derive(Deserialize)]
struct SendResult {
    message_id: String,
}

pub struct ReportMailer {
    client: Client,
    api_key: String,
}

impl ReportMailer {
    pub fn from_env() -> Result<Self, MailError> {
        let api_key = env::var("INFRAI_API_KEY").map_err(|_| MailError::MissingApiKey)?;
        Ok(Self {
            client: Client::new(),
            api_key,
        })
    }

    pub async fn dispatch(
        &self,
        event: &BuildEvent,
        recipient: &str,
    ) -> Result<DeliveryReceipt, DispatchError> {
        if let ReportDecision::Skip(reason) = report_decision(event) {
            return Err(DispatchError::Skipped(reason));
        }

        let summary = render_summary(event);
        let pdf = generate_pdf(&summary);
        let encoded = STANDARD.encode(pdf);
        let body = SendEmail {
            to: recipient,
            subject: format!("{} {} release report", event.project, event.release.version),
            html: format!(
                "<p>Build <code>{}</code> was promoted to <strong>{}</strong>.</p><p><a download=\"{}-{}.pdf\" href=\"data:application/pdf;base64,{}\">Download PDF report</a></p>",
                event.build_id, event.release.environment, event.project, event.release.version, encoded
            ),
        };
        let result = self
            .send(&body, &event.build_id)
            .await
            .map_err(DispatchError::Mail)?;
        Ok(DeliveryReceipt {
            message_id: result.message_id,
            build_id: event.build_id.clone(),
        })
    }

    async fn send(
        &self,
        body: &SendEmail<'_>,
        idempotency_key: &str,
    ) -> Result<SendResult, MailError> {
        for attempt in 0..MAX_ATTEMPTS {
            let response = self
                .client
                .request(reqwest::Method::POST, format!("{BASE_URL}/v1/email/send"))
                .bearer_auth(&self.api_key)
                .header("Idempotency-Key", idempotency_key)
                .json(body)
                .send()
                .await
                .map_err(MailError::Transport)?;
            let status = response.status();
            let retry_after = response
                .headers()
                .get(RETRY_AFTER)
                .and_then(|value| value.to_str().ok())
                .and_then(|value| value.parse::<u64>().ok());
            let envelope = response
                .json::<Envelope<SendResult>>()
                .await
                .map_err(MailError::Decode)?;

            if !envelope.ok {
                if status == StatusCode::TOO_MANY_REQUESTS && attempt + 1 < MAX_ATTEMPTS {
                    let seconds = retry_after.unwrap_or(1_u64 << attempt);
                    sleep(Duration::from_secs(seconds)).await;
                    continue;
                }
                let error = envelope.error.unwrap_or(ApiError {
                    code: None,
                    message: None,
                    hint: None,
                });
                return Err(MailError::Api {
                    status: status.as_u16(),
                    code: error.code.unwrap_or_else(|| "request_rejected".into()),
                    message: error
                        .message
                        .or(error.hint)
                        .unwrap_or_else(|| "request rejected".into()),
                });
            }
            if status.is_server_error() {
                return Err(MailError::Server {
                    status: status.as_u16(),
                });
            }
            return envelope.data.ok_or_else(|| MailError::Api {
                status: status.as_u16(),
                code: "missing_data".into(),
                message: "successful response contained no data".into(),
            });
        }
        unreachable!("retry loop always returns on its final attempt")
    }
}
