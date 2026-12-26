// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! The extractor the command line uses: any endpoint that speaks the OpenAI
//! chat completions protocol, local or hosted.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde_json::{Value, json};

use super::extract::parse_reply;

/// The base used when `ONTO_LLM_BASE_URL` is unset and `OPENAI_API_KEY` is.
pub const OPENAI_BASE: &str = "https://api.openai.com/v1";

/// The variable the key is read from unless `--api-key-env` names another.
pub const KEY_VAR: &str = "ONTO_LLM_API_KEY";

/// Where to send the chunks, and as whom.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelSettings {
    /// The endpoint's base, ending before `/chat/completions`.
    pub base_url: String,
    pub model: String,
    pub api_key: Option<String>,
}

/// What to set when the endpoint or the model is missing.
pub fn missing_model_help(what: &str) -> String {
    format!(
        "read needs a model to extract the facts, and {what}.

Set both, as flags or in the environment:
  --base-url URL     or ONTO_LLM_BASE_URL    an OpenAI-compatible endpoint, ending in /v1
  --model NAME       or ONTO_LLM_MODEL       a model that endpoint serves
and, if the endpoint needs a key, put it in ONTO_LLM_API_KEY, or name the
variable that holds it with --api-key-env.

With OPENAI_API_KEY set and no base URL, read uses {OPENAI_BASE}
with that key; the model must still be named.

For a local model with Ollama:
  ONTO_LLM_BASE_URL=http://localhost:11434/v1 ONTO_LLM_MODEL=<a model you have pulled> \\
    open-ontologies read <file-or-folder>

In an MCP client, no key is needed: the agent reads the documents itself
through onto_documents_read, onto_documents_add and onto_documents_report."
    )
}

/// The settings from the flags and the environment, `env` standing for the
/// environment so that tests need not change the real one.
pub fn resolve_settings(
    base_url: Option<&str>,
    model: Option<&str>,
    api_key_env: Option<&str>,
    env: impl Fn(&str) -> Option<String>,
) -> Result<ModelSettings, String> {
    let set = |v: Option<String>| v.filter(|s| !s.trim().is_empty());
    let openai_key = set(env("OPENAI_API_KEY"));
    let (base, from_openai) =
        match set(base_url.map(str::to_string)).or_else(|| set(env("ONTO_LLM_BASE_URL"))) {
            Some(b) => (Some(b), false),
            None => (openai_key.as_ref().map(|_| OPENAI_BASE.to_string()), true),
        };
    let model = set(model.map(str::to_string)).or_else(|| set(env("ONTO_LLM_MODEL")));
    let (base, model) = match (base, model) {
        (Some(b), Some(m)) => (b, m),
        (None, None) => return Err(missing_model_help("no endpoint and no model are set")),
        (None, Some(m)) => {
            return Err(missing_model_help(&format!(
                "the model is set ({m}) but no endpoint is"
            )));
        }
        (Some(b), None) => {
            return Err(missing_model_help(&format!(
                "the endpoint is set ({b}) but no model is"
            )));
        }
    };
    let api_key = match api_key_env {
        Some(var) => match set(env(var)) {
            Some(k) => Some(k),
            None => {
                return Err(format!(
                    "--api-key-env names {var}, and {var} is not set in the environment."
                ));
            }
        },
        None => set(env(KEY_VAR)).or(if from_openai || base.starts_with(OPENAI_BASE) {
            openai_key
        } else {
            None
        }),
    };
    Ok(ModelSettings {
        base_url: base.trim_end_matches('/').to_string(),
        model,
        api_key,
    })
}

/// A chat completions client for extraction.
pub struct Client {
    http: reqwest::Client,
    url: String,
    settings: ModelSettings,
    max_tokens: u32,
    /// Whether to ask for `response_format` `json_object`. Turned off for the
    /// rest of the run the first time the endpoint refuses it.
    json_object: AtomicBool,
}

impl Client {
    pub fn new(
        settings: ModelSettings,
        timeout: Duration,
        max_tokens: u32,
    ) -> anyhow::Result<Self> {
        let http = reqwest::Client::builder().timeout(timeout).build()?;
        Ok(Self {
            http,
            url: format!("{}/chat/completions", settings.base_url),
            settings,
            max_tokens,
            json_object: AtomicBool::new(true),
        })
    }

    /// The facts the model reads in `passage`. A reply that cannot be read
    /// is fed back once with the reason.
    pub async fn extract(&self, instructions: &str, passage: &str) -> Result<Vec<Value>, String> {
        let mut messages = vec![
            json!({"role": "system", "content": instructions}),
            json!({"role": "user", "content": passage}),
        ];
        let first = self.complete(&messages).await?;
        match parse_reply(&first) {
            Ok(facts) => Ok(facts),
            Err(why) => {
                messages.push(json!({"role": "assistant", "content": first}));
                messages.push(json!({"role": "user", "content": format!(
                    "That reply could not be read: {why}. Reply again with one JSON object of the form {{\"facts\": [...]}} and nothing else."
                )}));
                let second = self.complete(&messages).await?;
                parse_reply(&second).map_err(|again| {
                    format!("the reply could not be read ({why}), nor the second one ({again})")
                })
            }
        }
    }

    /// One reply's `content` to `system` and `user`, as it came.
    pub async fn ask(&self, system: &str, user: &str) -> Result<String, String> {
        self.complete(&[
            json!({"role": "system", "content": system}),
            json!({"role": "user", "content": user}),
        ])
        .await
    }

    async fn post(&self, body: &Value) -> Result<(reqwest::StatusCode, String), String> {
        let mut request = self.http.post(&self.url).json(body);
        if let Some(key) = &self.settings.api_key {
            request = request.bearer_auth(key);
        }
        let response = request.send().await.map_err(|e| {
            if e.is_timeout() {
                format!("{} did not answer in time", self.url)
            } else {
                format!("could not reach {}: {e}", self.url)
            }
        })?;
        let status = response.status();
        let text = response
            .text()
            .await
            .map_err(|e| format!("the reply from {} could not be read: {e}", self.url))?;
        Ok((status, text))
    }

    /// One completion's `content`. `reasoning_content`, which reasoning
    /// models send beside it, is not read.
    async fn complete(&self, messages: &[Value]) -> Result<String, String> {
        let mut body = json!({
            "model": self.settings.model,
            "messages": messages,
            "temperature": 0,
            "max_tokens": self.max_tokens,
        });
        let asked_json = self.json_object.load(Ordering::Relaxed);
        if asked_json {
            body["response_format"] = json!({"type": "json_object"});
        }
        let (mut status, mut text) = self.post(&body).await?;
        if asked_json && status.is_client_error() && status != reqwest::StatusCode::UNAUTHORIZED {
            // An endpoint that does not take `response_format` refuses the
            // whole request; ask again without it, and stop asking.
            if let Some(o) = body.as_object_mut() {
                o.remove("response_format");
            }
            let (s, t) = self.post(&body).await?;
            if s.is_success() {
                self.json_object.store(false, Ordering::Relaxed);
            }
            (status, text) = (s, t);
        }
        if !status.is_success() {
            let mut shown: String = text.chars().take(300).collect();
            if shown.len() < text.len() {
                shown.push_str("...");
            }
            return Err(format!("{} answered {status}: {shown}", self.url));
        }
        let reply: Value = serde_json::from_str(&text)
            .map_err(|e| format!("{} sent a reply that is not JSON: {e}", self.url))?;
        let choice = &reply["choices"][0];
        let content = choice["message"]["content"].as_str().unwrap_or_default();
        if content.trim().is_empty() && choice["finish_reason"] == "length" {
            return Err(format!(
                "the model used its {} tokens before it gave an answer; raise --max-tokens",
                self.max_tokens
            ));
        }
        Ok(content.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env_of(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let pairs: Vec<(String, String)> = pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        move |k| pairs.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone())
    }

    #[test]
    fn nothing_set_says_what_to_set() {
        let err = resolve_settings(None, None, None, env_of(&[])).unwrap_err();
        assert!(err.contains("no endpoint and no model are set"), "{err}");
        for needed in [
            "ONTO_LLM_BASE_URL",
            "ONTO_LLM_MODEL",
            "--base-url",
            "--model",
            "localhost:11434",
            "onto_documents_read",
        ] {
            assert!(err.contains(needed), "{needed} missing from: {err}");
        }
    }

    #[test]
    fn flags_win_over_the_environment() {
        let s = resolve_settings(
            Some("http://flag/v1/"),
            Some("flag-model"),
            None,
            env_of(&[
                ("ONTO_LLM_BASE_URL", "http://env/v1"),
                ("ONTO_LLM_MODEL", "env-model"),
                ("ONTO_LLM_API_KEY", "k"),
            ]),
        )
        .unwrap();
        assert_eq!(s.base_url, "http://flag/v1");
        assert_eq!(s.model, "flag-model");
        assert_eq!(s.api_key.as_deref(), Some("k"));
    }

    #[test]
    fn an_openai_key_alone_gives_the_openai_base_and_still_needs_a_model() {
        let err =
            resolve_settings(None, None, None, env_of(&[("OPENAI_API_KEY", "sk")])).unwrap_err();
        assert!(
            err.contains("the endpoint is set (https://api.openai.com/v1) but no model is"),
            "{err}"
        );
        let s =
            resolve_settings(None, Some("m"), None, env_of(&[("OPENAI_API_KEY", "sk")])).unwrap();
        assert_eq!(s.base_url, OPENAI_BASE);
        assert_eq!(s.api_key.as_deref(), Some("sk"));
    }

    #[test]
    fn the_openai_key_is_not_sent_to_another_endpoint() {
        let s = resolve_settings(
            None,
            None,
            None,
            env_of(&[
                ("ONTO_LLM_BASE_URL", "http://localhost:1/v1"),
                ("ONTO_LLM_MODEL", "m"),
                ("OPENAI_API_KEY", "sk"),
            ]),
        )
        .unwrap();
        assert_eq!(s.api_key, None);
    }

    #[test]
    fn api_key_env_names_the_variable_and_must_be_set() {
        let env = env_of(&[
            ("ONTO_LLM_BASE_URL", "http://x/v1"),
            ("ONTO_LLM_MODEL", "m"),
            ("MY_KEY", "secret"),
        ]);
        let s = resolve_settings(None, None, Some("MY_KEY"), &env).unwrap();
        assert_eq!(s.api_key.as_deref(), Some("secret"));
        let err = resolve_settings(None, None, Some("OTHER"), &env).unwrap_err();
        assert!(err.contains("OTHER is not set"), "{err}");
    }
}
