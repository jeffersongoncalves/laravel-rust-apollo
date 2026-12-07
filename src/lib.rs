//! Apollo.io API client for Laravel for Rust: people and company search, person enrichment
//! (single and bulk) and company enrichment.

use std::fmt;

use laravel::config::{Config, Env};
use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;
use laravel::http::client::{self, PendingRequest};
use serde_json::{Map, Value, json};

/// Package config, read from `APOLLO_*` env vars.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApolloConfig {
    /// `APOLLO_API_KEY`.
    pub api_key: String,
    /// Page size of searches. `APOLLO_DEFAULT_PER_PAGE`, default 25.
    pub default_per_page: u32,
    /// `APOLLO_API_URL`, default `https://api.apollo.io/api/v1`.
    pub api_url: String,
}

impl Default for ApolloConfig {
    fn default() -> Self {
        Self {
            api_key: String::new(),
            default_per_page: 25,
            api_url: "https://api.apollo.io/api/v1".into(),
        }
    }
}

/// A failed call.
#[derive(Debug)]
pub enum ApolloError {
    /// A required argument is missing; nothing was sent.
    InvalidArgument(&'static str),
    /// Apollo refused the call: its `message`, `error` or first error title, the HTTP status and
    /// the whole JSON body.
    Api {
        status: u16,
        message: String,
        body: Value,
    },
    Http(client::Error),
}

impl fmt::Display for ApolloError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidArgument(message) => f.write_str(message),
            Self::Api { message, .. } => f.write_str(message),
            Self::Http(error) => write!(f, "Apollo request failed: {error}"),
        }
    }
}

impl std::error::Error for ApolloError {}

pub type Result<T> = std::result::Result<T, ApolloError>;

/// People search filters (`/mixed_people/search`). Empty fields aren't sent.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PeopleSearch {
    pub page: Option<u32>,
    pub per_page: Option<u32>,
    pub titles: Vec<String>,
    pub locations: Vec<String>,
    pub seniorities: Vec<String>,
    /// e.g. `"1,10"`, `"11,50"`.
    pub employee_ranges: Vec<String>,
    pub keywords: Option<String>,
}

/// Company search filters (`/mixed_companies/search`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CompanySearch {
    pub page: Option<u32>,
    pub per_page: Option<u32>,
    pub locations: Vec<String>,
    pub employee_ranges: Vec<String>,
    pub keywords: Option<String>,
}

/// Who to enrich (`/people/match`): `email`, `linkedin_url`, or `first_name` + `domain`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PersonMatch {
    pub email: Option<String>,
    pub first_name: Option<String>,
    pub last_name: Option<String>,
    pub domain: Option<String>,
    pub linkedin_url: Option<String>,
}

fn put_list(body: &mut Map<String, Value>, key: &str, values: &[String]) {
    if !values.is_empty() {
        body.insert(key.into(), json!(values));
    }
}

fn put_text(body: &mut Map<String, Value>, key: &str, value: Option<&String>) {
    if let Some(value) = value.filter(|v| !v.is_empty()) {
        body.insert(key.into(), json!(value));
    }
}

/// Apollo.io API client.
#[derive(Debug, Clone, Default)]
pub struct Apollo {
    config: ApolloConfig,
}

#[allow(clippy::missing_errors_doc)]
impl Apollo {
    #[must_use]
    pub fn new(config: ApolloConfig) -> Self {
        Self { config }
    }

    /// POST to any endpoint; the key goes in the body (`api_key`) and the `X-Api-Key` header.
    pub async fn post(&self, path: &str, body: Value) -> Result<Value> {
        let mut body = match body {
            Value::Object(map) => map,
            _ => Map::new(),
        };
        body.insert("api_key".into(), json!(self.config.api_key));
        let response = PendingRequest::new()
            .base_url(self.config.api_url.trim_end_matches('/'))
            .accept_json()
            .header("X-Api-Key", &self.config.api_key)
            .post(path)
            .json(Value::Object(body))
            .send()
            .await
            .map_err(ApolloError::Http)?;
        let body: Value = response.json().unwrap_or(Value::Null);
        if response.failed() {
            let status = response.status().as_u16();
            let message = body["message"]
                .as_str()
                .or_else(|| body["error"].as_str())
                .or_else(|| body["errors"][0]["title"].as_str())
                .map_or_else(
                    || format!("Apollo API error (HTTP {status})."),
                    str::to_owned,
                );
            return Err(ApolloError::Api {
                status,
                message,
                body,
            });
        }
        Ok(body)
    }

    fn paging(&self, page: Option<u32>, per_page: Option<u32>) -> Map<String, Value> {
        let mut body = Map::new();
        body.insert("page".into(), json!(page.unwrap_or(1)));
        body.insert(
            "per_page".into(),
            json!(per_page.unwrap_or(self.config.default_per_page)),
        );
        body
    }

    pub async fn search_people(&self, filters: &PeopleSearch) -> Result<Value> {
        let mut body = self.paging(filters.page, filters.per_page);
        put_list(&mut body, "person_titles", &filters.titles);
        put_list(&mut body, "person_locations", &filters.locations);
        put_list(&mut body, "person_seniorities", &filters.seniorities);
        put_list(
            &mut body,
            "organization_num_employees_ranges",
            &filters.employee_ranges,
        );
        put_text(&mut body, "q_keywords", filters.keywords.as_ref());
        self.post("/mixed_people/search", Value::Object(body)).await
    }

    pub async fn enrich_person(&self, person: &PersonMatch) -> Result<Value> {
        let has = |v: &Option<String>| v.as_ref().is_some_and(|v| !v.is_empty());
        if !has(&person.email)
            && !has(&person.linkedin_url)
            && !(has(&person.first_name) && has(&person.domain))
        {
            return Err(ApolloError::InvalidArgument(
                "Provide \"email\", \"linkedin_url\", or both \"first_name\" and \"domain\".",
            ));
        }
        let mut body = Map::new();
        put_text(&mut body, "email", person.email.as_ref());
        put_text(&mut body, "first_name", person.first_name.as_ref());
        put_text(&mut body, "last_name", person.last_name.as_ref());
        put_text(&mut body, "domain", person.domain.as_ref());
        put_text(&mut body, "linkedin_url", person.linkedin_url.as_ref());
        self.post("/people/match", Value::Object(body)).await
    }

    /// Enrich up to 10 people by email (`/people/bulk_match`).
    pub async fn bulk_enrich_people(&self, emails: &[&str]) -> Result<Value> {
        if emails.is_empty() {
            return Err(ApolloError::InvalidArgument(
                "The \"emails\" array must not be empty.",
            ));
        }
        let details: Vec<Value> = emails
            .iter()
            .map(|email| json!({ "email": email.trim() }))
            .collect();
        self.post("/people/bulk_match", json!({ "details": details }))
            .await
    }

    pub async fn search_companies(&self, filters: &CompanySearch) -> Result<Value> {
        let mut body = self.paging(filters.page, filters.per_page);
        put_list(&mut body, "organization_locations", &filters.locations);
        put_list(
            &mut body,
            "organization_num_employees_ranges",
            &filters.employee_ranges,
        );
        put_text(&mut body, "q_keywords", filters.keywords.as_ref());
        self.post("/mixed_companies/search", Value::Object(body))
            .await
    }

    pub async fn enrich_company(&self, domain: &str) -> Result<Value> {
        if domain.is_empty() {
            return Err(ApolloError::InvalidArgument(
                "The \"domain\" argument must not be empty.",
            ));
        }
        self.post("/organizations/enrich", json!({ "domain": domain }))
            .await
    }
}

/// Reads `APOLLO_*` and registers a shared [`Apollo`] (`Inject<Apollo>`).
pub struct ApolloServiceProvider;

impl ServiceProvider for ApolloServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        let defaults = ApolloConfig::default();
        config.set(ApolloConfig {
            api_key: env.get("APOLLO_API_KEY").unwrap_or_default(),
            default_per_page: env
                .get("APOLLO_DEFAULT_PER_PAGE")
                .unwrap_or(defaults.default_per_page),
            api_url: env
                .get::<String>("APOLLO_API_URL")
                .filter(|v| !v.is_empty())
                .unwrap_or(defaults.api_url),
        });
    }

    fn register(&self, app: &mut Registrar) {
        let config = app.config().section::<ApolloConfig>().clone();
        app.instance(Apollo::new(config));
    }
}
