use laravel::config::Env;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel_rust_whatsapp_widget::{
    AgentJson, WhatsappAgent, WhatsappWidgetConfig, WhatsappWidgetServiceProvider, head, widget,
};

fn closed_now() -> Option<String> {
    Some("Closed · opens Monday at 09:00".to_owned())
}

/// Host page rendering the widget the way an app layout would.
async fn page() -> laravel::Result<String> {
    Ok(format!(
        "{}\n{}",
        head()?.into_string(),
        widget().await?.into_string()
    ))
}

fn app(
    name: &str,
    extra: &[(&'static str, &'static str)],
    configure: fn(&mut WhatsappWidgetConfig),
) -> Application {
    let mut env = vec![
        ("APP_ENV".to_owned(), "testing".to_owned()),
        (
            "APP_KEY".to_owned(),
            "base64:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=".to_owned(),
        ),
        ("APP_URL".to_owned(), "https://example.com".to_owned()),
        ("APP_NAME".to_owned(), "Acme".to_owned()),
        ("WHATSAPP_KEY".to_owned(), "secret-key".to_owned()),
        ("SESSION_DRIVER".to_owned(), "memory".to_owned()),
        ("DB_CONNECTION".to_owned(), "primary".to_owned()),
        (
            "DATABASE_URL".to_owned(),
            format!("sqlite://target/whatsapp-widget-{name}.sqlite?mode=rwc"),
        ),
    ];
    env.extend(
        extra
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned())),
    );
    Application::configure()
        .replace_env(Env::from_iter(env))
        .with_providers(|providers| {
            providers.add(WhatsappWidgetServiceProvider);
        })
        .with_config(move |config, _| configure(config.section_mut::<WhatsappWidgetConfig>()))
        .refresh_database()
        .create()
}

async fn agent(app: &Application, name: &str, active: bool, text: Option<&str>) -> WhatsappAgent {
    let (name, text) = (name.to_owned(), text.map(str::to_owned));
    app.scope(async || {
        create!(WhatsappAgent {
            active,
            name,
            phone: "+5511999999999",
            text,
            image: None::<String>,
        })
        .await
    })
    .await
    .unwrap()
}

async fn render(app: &Application) -> String {
    app.scope(async || page().await).await.unwrap()
}

#[tokio::test]
async fn renders_the_widget() {
    let app = app(
        "render",
        &[
            ("WHATSAPP_WIDGET_LOCALE", "pt-BR"),
            ("WHATSAPP_WIDGET_POSITION", "left"),
        ],
        |c| c.colors.primary = "#abc123".to_owned(),
    );
    agent(&app, "Ana", true, None).await;
    agent(&app, "Hidden", false, None).await;

    let html = render(&app).await;
    for needle in [
        "--ww-primary: #abc123;",
        "/vendor/whatsapp-widget/css/app.css?id=",
        "bottom-left",
        r#"<div id="notification-badge">1</div>"#,
        "Acme",
        "Estamos disponíveis",
        "/whatsapp-widget/redirect/1?",
        "signature=",
        "Ana",
        "ww-whatsapp-audio",
        "var playSingleDay = true;",
    ] {
        assert!(html.contains(needle), "missing {needle}:\n{html}");
    }
    assert!(!html.contains("Hidden"), "inactive agent rendered");
    app.get("/vendor/whatsapp-widget/css/app.css")
        .await
        .assert_ok();
    app.get("/vendor/whatsapp-widget/images/whatsapp-icon-a.svg")
        .await
        .assert_ok();
}

#[tokio::test]
async fn no_agents_and_closed_hours() {
    let app = app(
        "closed",
        &[("WHATSAPP_WIDGET_WHEN_CLOSED", "closed")],
        |c| {
            c.closed = Some(closed_now);
        },
    );
    assert!(!render(&app).await.contains("ww-container"));
    agent(&app, "Ana", true, None).await;
    let html = render(&app).await;
    assert!(html.contains("Closed · opens Monday at 09:00"), "{html}");
    assert!(html.contains("Offline") && html.contains(r#"class="unavailable""#));
    assert!(!html.contains("ww-whatsapp-audio"), "audio while closed");

    let hidden = self::app("hide", &[("WHATSAPP_WIDGET_WHEN_CLOSED", "hide")], |c| {
        c.closed = Some(closed_now);
    });
    agent(&hidden, "Ana", true, None).await;
    assert!(!render(&hidden).await.contains("ww-container"));
}

#[tokio::test]
async fn redirect_page() {
    let app = app("redirect", &[], |c| {
        c.icons.redirect = Some("https://cdn.test/icon.png".to_owned());
    });
    let a = agent(&app, "Ana", true, Some(r#"Hi "there" </script>"#)).await;
    let link = app.scope(async || a.link()).await.unwrap();
    assert!(link.contains("ref=https%3A%2F%2Fexample.com"), "{link}");
    assert!(link.contains("number=%2B5511999999999"), "{link}");

    let response = app.get(&link).await;
    response.assert_ok();
    let body = response.text();
    for needle in [
        "Redirecting to Ana...",
        "https://cdn.test/icon.png",
        "--ww-redirect-accent: #03cc0b;",
        "/vendor/whatsapp-widget/js/wa-redirect.js",
        r#"= "https://wa.me/5511999999999?text=Hi+%22there%22+%3C%2Fscript%3E";"#,
    ] {
        assert!(body.contains(needle), "missing {needle}:\n{body}");
    }

    app.get("/whatsapp-widget/redirect/1")
        .await
        .assert_status(403);
    app.get(link.replace("agent=1", "agent=2"))
        .await
        .assert_status(403);
    let missing = app
        .scope(async || {
            WhatsappAgent {
                id: 999,
                ..a.clone()
            }
            .link()
        })
        .await
        .unwrap();
    app.get(&missing).await.assert_status(404);
}

#[tokio::test]
async fn agents_api() {
    let app = app("api", &[], |_| {});
    let a = agent(&app, "Ana", true, None).await;
    agent(&app, "Hidden", false, None).await;

    app.get("/api/whatsapps").await.assert_status(403);
    app.get("/api/whatsapps?token=wrong")
        .await
        .assert_status(403);
    let response = app.get("/api/whatsapps?token=secret-key").await;
    response.assert_ok();
    let list: Vec<AgentJson> = serde_json::from_str(&response.text()).unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!((list[0].id, list[0].name.as_str()), (a.id, "Ana"));
    assert_eq!(list[0].image_url, None);
    assert!(list[0].link.contains("/whatsapp-widget/redirect/1?"));

    let url = app
        .scope(async || {
            laravel::storage::fake("public")?;
            let mut a = a;
            update!(a {
                image: Some("agents/photo.png".to_owned())
            })
            .await?;
            a.image_url().await
        })
        .await
        .unwrap();
    assert!(url.is_some_and(|u| u.ends_with("agents/photo.png")));

    let no_key = self::app("nokey", &[("WHATSAPP_KEY", "")], |_| {});
    no_key.get("/api/whatsapps?token=").await.assert_status(403);
}
