use laravel::config::Env;
use laravel::http::client;
use laravel::testing::prelude::*;
use laravel_rust_apollo::{Apollo, ApolloConfig, ApolloError, PeopleSearch, PersonMatch};
use serde_json::{Value, json};

fn apollo() -> Apollo {
    Apollo::new(ApolloConfig {
        api_key: "key".into(),
        ..ApolloConfig::default()
    })
}

fn app() -> Application {
    Application::configure()
        .replace_env(Env::default())
        .create()
}

#[tokio::test]
async fn searches_and_enriches() {
    app()
        .scope(async || {
            let http = client::fake().with("*", json!({ "people": [] }));
            let apollo = apollo();
            apollo
                .search_people(&PeopleSearch {
                    titles: vec!["CTO".into(), "VP Engineering".into()],
                    employee_ranges: vec!["11,50".into()],
                    ..PeopleSearch::default()
                })
                .await?;
            apollo
                .enrich_person(&PersonMatch {
                    first_name: Some("Ann".into()),
                    domain: Some("acme.com".into()),
                    ..PersonMatch::default()
                })
                .await?;
            apollo.bulk_enrich_people(&[" a@acme.com "]).await?;

            let sent = http.sent();
            assert_eq!(
                sent[0].url(),
                "https://api.apollo.io/api/v1/mixed_people/search"
            );
            assert_eq!(sent[0].header("x-api-key"), Some("key"));
            assert_eq!(
                sent[0].json::<Value>().unwrap(),
                json!({
                    "api_key": "key", "page": 1, "per_page": 25,
                    "person_titles": ["CTO", "VP Engineering"],
                    "organization_num_employees_ranges": ["11,50"],
                })
            );
            assert_eq!(
                sent[1].json::<Value>().unwrap(),
                json!({ "api_key": "key", "first_name": "Ann", "domain": "acme.com" })
            );
            assert_eq!(
                sent[2].json::<Value>().unwrap()["details"],
                json!([{ "email": "a@acme.com" }])
            );
            Ok::<(), laravel::Error>(())
        })
        .await
        .unwrap();
}

#[tokio::test]
async fn errors() {
    app()
        .scope(async || {
            let _http = client::fake().with(
                "*",
                client::response()
                    .status(401)
                    .json(json!({ "error": "Invalid access credentials." })),
            );
            let apollo = apollo();
            assert!(matches!(
                apollo
                    .enrich_person(&PersonMatch {
                        first_name: Some("Ann".into()),
                        ..PersonMatch::default()
                    })
                    .await,
                Err(ApolloError::InvalidArgument(_))
            ));
            assert!(matches!(
                apollo.enrich_company("").await,
                Err(ApolloError::InvalidArgument(_))
            ));
            assert!(matches!(
                apollo.bulk_enrich_people(&[]).await,
                Err(ApolloError::InvalidArgument(_))
            ));
            match apollo.enrich_company("acme.com").await {
                Err(ApolloError::Api {
                    status, message, ..
                }) => {
                    assert_eq!(
                        (status, message.as_str()),
                        (401, "Invalid access credentials.")
                    );
                }
                other => panic!("{other:?}"),
            }
            Ok::<(), laravel::Error>(())
        })
        .await
        .unwrap();
}
