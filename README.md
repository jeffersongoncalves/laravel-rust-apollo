![Laravel Rust Apollo](banners/laravel-rust-apollo.png)

# Laravel Rust Apollo

[![Release](https://img.shields.io/github/v/release/jeffersongoncalves/laravel-rust-apollo?style=flat-square)](https://github.com/jeffersongoncalves/laravel-rust-apollo/releases)
[![Tests](https://img.shields.io/github/actions/workflow/status/jeffersongoncalves/laravel-rust-apollo/tests.yml?branch=main&label=tests&style=flat-square)](https://github.com/jeffersongoncalves/laravel-rust-apollo/actions/workflows/tests.yml)
[![License](https://img.shields.io/github/license/jeffersongoncalves/laravel-rust-apollo?style=flat-square)](LICENSE.md)

[Apollo.io](https://www.apollo.io/) API client for [Laravel for Rust](https://laravel.com/rust): people and company search, person enrichment (single and bulk) and company enrichment.

Rust port of [jeffersongoncalves/laravel-apollo](https://github.com/jeffersongoncalves/laravel-apollo). The PHP package's comma-separated filter strings are `Vec<String>` fields here.

> Laravel for Rust is in beta (0.x). This crate follows it and may break with it until 1.0.

## Installation

```toml
[dependencies]
laravel-rust-apollo = { git = "https://github.com/jeffersongoncalves/laravel-rust-apollo" }
```

```rust
providers.add(laravel_rust_apollo::ApolloServiceProvider);
```

| Env | Default | |
|---|---|---|
| `APOLLO_API_KEY` | empty | Sent in the body (`api_key`) and as `X-Api-Key` |
| `APOLLO_DEFAULT_PER_PAGE` | `25` | Page size of searches |
| `APOLLO_API_URL` | `https://api.apollo.io/api/v1` | |

## Usage

```rust
use laravel::container::Inject;
use laravel_rust_apollo::{Apollo, CompanySearch, PeopleSearch, PersonMatch};

async fn prospects(apollo: Inject<Apollo>) -> laravel::Result<()> {
    let people = apollo
        .search_people(&PeopleSearch {
            titles: vec!["CTO".into()],
            locations: vec!["Brazil".into()],
            employee_ranges: vec!["11,50".into()],
            ..PeopleSearch::default()
        })
        .await?;
    let ann = apollo
        .enrich_person(&PersonMatch { email: Some("ann@acme.com".into()), ..PersonMatch::default() })
        .await?;
    let many = apollo.bulk_enrich_people(&["a@acme.com", "b@acme.com"]).await?;
    let acme = apollo.enrich_company("acme.com").await?;
    let companies = apollo
        .search_companies(&CompanySearch { keywords: Some("fintech".into()), ..CompanySearch::default() })
        .await?;
    Ok(())
}
```

Searches default to page 1 and the configured page size. `enrich_person` needs an `email`, a `linkedin_url`, or a `first_name` with a `domain`. Every call returns the API's JSON as `serde_json::Value`; `post` reaches any other endpoint.

## Errors

`Result<Value, ApolloError>`: `InvalidArgument` (nothing was sent), `Api { status, message, body }` with Apollo's `message`, `error` or first error title, `Http(..)`.

## Testing

```bash
cargo test
```

## License

The MIT License (MIT). See [LICENSE](LICENSE.md).
