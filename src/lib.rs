//! Floating WhatsApp contact widget for Laravel for Rust.
//!
//! Active agents from the `whatsapp_agents` table each link to a signed redirect page that
//! forwards the visitor to `wa.me`. [`head`] and [`widget`] render the markup to put in your
//! layout; `GET /api/whatsapps?token=..` lists the active agents as JSON.

use laravel::config::{Config, Env};
use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;
use laravel::http::middleware::ValidateSignature;
use laravel::http::{Json, Request};
use laravel::model::model;
use laravel::time::Timestamp;
use laravel::view::{Html, View, view};
use serde::Serialize;

mod lang;

pub use lang::{LOCALES, Messages, translate};

/// The views and assets namespace: views `whatsapp-widget::head|body|redirect`, assets under
/// `/vendor/whatsapp-widget/`.
pub const NAMESPACE: &str = "whatsapp-widget";

/// Floating button and modal colors.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Colors {
    pub primary: String,
    pub primary_text: String,
    pub badge: String,
    pub modal_bg: String,
    pub modal_text: String,
    pub modal_muted: String,
    pub online: String,
}

/// Redirect (loading) page colors.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct RedirectColors {
    pub background: String,
    pub text: String,
    pub name: String,
    pub accent: String,
    pub spinner: String,
}

/// Public URLs replacing the bundled icons; `None` keeps the default.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Icons {
    /// Floating button and modal header icon.
    pub trigger: Option<String>,
    /// Fallback avatar for agents without an image.
    pub avatar: Option<String>,
    /// Small icon on the redirect page.
    pub redirect: Option<String>,
}

/// Reports whether the business is closed right now: `Some(status)` when closed, such as
/// `"Closed · opens Monday at 09:00"`, `None` when open.
pub type ClosedHook = fn() -> Option<String>;

/// Package config. Override fields in `with_config` via `section_mut::<WhatsappWidgetConfig>()`.
#[derive(Clone, Debug, Serialize)]
pub struct WhatsappWidgetConfig {
    /// `WHATSAPP_WIDGET_AUDIO`, default true: play a notification sound.
    pub audio: bool,
    /// `WHATSAPP_WIDGET_PLAY_AUDIO_DAILY`, default true: once a day instead of on every page.
    pub play_audio_daily: bool,
    /// `WHATSAPP_WIDGET_DISK`, default `public`: disk holding agent images.
    pub disk: String,
    /// `APP_URL`: the `ref` parameter of agent links.
    pub url: String,
    /// `APP_NAME`: shown in the widget header.
    pub name: String,
    /// `WHATSAPP_KEY`: token `/api/whatsapps` requires. Empty = always 403.
    #[serde(skip)]
    pub key: String,
    /// `WHATSAPP_WIDGET_LOCALE`, default `en`. See [`LOCALES`].
    pub locale: String,
    /// `WHATSAPP_WIDGET_POSITION`: `right` (default) or `left`.
    pub position: String,
    /// `WHATSAPP_WIDGET_WHEN_CLOSED`: what to do while [`closed`](Self::closed) reports closed.
    /// `hide` renders nothing, `closed` shows the status with the agents offline, anything else
    /// ignores it.
    pub when_closed: Option<String>,
    /// Open-hours hook (PHP detects `laravel-open-hours`); `None` = always open.
    #[serde(skip)]
    pub closed: Option<ClosedHook>,
    pub colors: Colors,
    pub redirect: RedirectColors,
    pub icons: Icons,
}

impl Default for WhatsappWidgetConfig {
    fn default() -> Self {
        let s = str::to_owned;
        Self {
            audio: true,
            play_audio_daily: true,
            disk: s("public"),
            url: s("http://localhost"),
            name: s("Laravel App"),
            key: String::new(),
            locale: s("en"),
            position: s("right"),
            when_closed: None,
            closed: None,
            colors: Colors {
                primary: s("#03cc0b"),
                primary_text: s("#ffffff"),
                badge: s("#ff0000"),
                modal_bg: s("#ffffff"),
                modal_text: s("#000000"),
                modal_muted: s("#bababa"),
                online: s("#03cc0b"),
            },
            redirect: RedirectColors {
                background: s("#f1f1f1"),
                text: s("#7e7e7e"),
                name: s("#333333"),
                accent: s("#03cc0b"),
                spinner: s("#92d1c3"),
            },
            icons: Icons::default(),
        }
    }
}

impl WhatsappWidgetConfig {
    /// The texts of [`locale`](Self::locale).
    #[must_use]
    pub fn messages(&self) -> &'static Messages {
        translate(&self.locale)
    }

    /// `Some("hide" | "closed", status)` while the hook reports closed and `when_closed` is set.
    fn closed_mode(&self) -> Option<(&str, String)> {
        let mode = self
            .when_closed
            .as_deref()
            .filter(|m| matches!(*m, "hide" | "closed"))?;
        Some((mode, (self.closed?)()?))
    }
}

fn config() -> WhatsappWidgetConfig {
    laravel::config::config()
        .section::<WhatsappWidgetConfig>()
        .clone()
}

/// A WhatsApp agent.
#[model(table = "whatsapp_agents")]
pub struct WhatsappAgent {
    pub id: i64,
    pub active: bool,
    pub name: String,
    pub phone: String,
    /// Pre-fills the WhatsApp message.
    pub text: Option<String>,
    /// Path on the configured disk.
    pub image: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl WhatsappAgent {
    /// The active agents.
    ///
    /// # Errors
    ///
    /// Fails when the query fails.
    pub async fn all_active() -> laravel::Result<Vec<Self>> {
        Self::query().filter(Self::active.eq(true)).get().await
    }

    /// The image's public URL on the configured disk, `None` without an image.
    ///
    /// # Errors
    ///
    /// Fails when the disk doesn't exist or has no public URL.
    pub async fn image_url(&self) -> laravel::Result<Option<String>> {
        match self.image.as_deref().filter(|i| !i.is_empty()) {
            None => Ok(None),
            Some(image) => Ok(Some(
                laravel::storage::disk(&config().disk)?.url(image).await?,
            )),
        }
    }

    /// The signed redirect URL, with `agent`, `number` and `ref` (`APP_URL`) query parameters.
    ///
    /// # Errors
    ///
    /// Fails without `APP_KEY`.
    pub fn link(&self) -> laravel::Result<String> {
        let id = self.id.to_string();
        laravel::url::signed_route(
            redirect,
            [
                ("whatsapp_agent", id.clone()),
                ("agent", id),
                ("number", self.phone.clone()),
                ("ref", config().url),
            ],
        )
    }

    /// The `wa.me` link the redirect page forwards to.
    #[must_use]
    pub fn whatsapp_url(&self) -> String {
        let text: String =
            form_urlencoded::byte_serialize(self.text.as_deref().unwrap_or_default().as_bytes())
                .collect();
        format!("https://wa.me/{}?text={text}", self.phone.replace('+', ""))
    }

    async fn avatar(&self, config: &WhatsappWidgetConfig) -> laravel::Result<String> {
        Ok(match self.image_url().await? {
            Some(url) => url,
            None => config.icons.avatar.clone().unwrap_or_else(|| {
                laravel::url::vendor_asset(NAMESPACE, "images/whatsapp-icon-logo.svg")
            }),
        })
    }
}

#[derive(Serialize)]
struct Page<'a> {
    config: &'a WhatsappWidgetConfig,
}

/// The `whatsapp-widget::head` view: color variables, stylesheet and script. Put it in `<head>`
/// (pass it to your layout with `View::with_html`).
///
/// # Errors
///
/// Fails when the view fails to render.
pub fn head() -> laravel::Result<Html> {
    view(format!("{NAMESPACE}::head"), Page { config: &config() }).render()
}

#[derive(Serialize)]
struct AgentView {
    id: i64,
    name: String,
    phone: String,
    link: String,
    avatar: String,
}

#[derive(Serialize)]
struct Body<'a> {
    config: &'a WhatsappWidgetConfig,
    t: &'static Messages,
    closed: bool,
    status: String,
    trigger_icon: String,
    agents: Vec<AgentView>,
}

/// The `whatsapp-widget::body` view with the active agents. Empty without agents, or while
/// closed with `when_closed = "hide"`. Put it before `</body>`.
///
/// # Errors
///
/// Fails when the query, a link or the view fails.
pub async fn widget() -> laravel::Result<Html> {
    let config = config();
    let (mode, status) = config.closed_mode().unwrap_or_default();
    if mode == "hide" {
        return Ok(Html::raw(String::new()));
    }
    let agents = WhatsappAgent::all_active().await?;
    if agents.is_empty() {
        return Ok(Html::raw(String::new()));
    }
    let mut list = Vec::with_capacity(agents.len());
    for agent in agents {
        list.push(AgentView {
            link: agent.link()?,
            avatar: agent.avatar(&config).await?,
            id: agent.id,
            name: agent.name,
            phone: agent.phone,
        });
    }
    let body =
        Body {
            t: config.messages(),
            closed: mode == "closed",
            status,
            trigger_icon: config.icons.trigger.clone().unwrap_or_else(|| {
                laravel::url::vendor_asset(NAMESPACE, "images/whatsapp-icon-a.svg")
            }),
            agents: list,
            config: &config,
        };
    view(format!("{NAMESPACE}::body"), body).render()
}

#[derive(Serialize)]
struct RedirectPage<'a> {
    config: &'a WhatsappWidgetConfig,
    t: &'static Messages,
    lang: String,
    agent: WhatsappAgent,
    whatsapp_url: String,
    avatar: String,
    redirect_icon: String,
}

/// Signed `GET /whatsapp-widget/redirect/{whatsapp_agent}`: a page forwarding to the agent's
/// `wa.me` link after 2-3 seconds. `403` on a bad signature, `404` for an unknown agent.
///
/// # Errors
///
/// As above, or when the database fails.
pub async fn redirect(request: Request) -> laravel::Result<View> {
    let id: i64 = request
        .route("whatsapp_agent")
        .and_then(|id| id.parse().ok())
        .ok_or_else(|| laravel::abort(404))?;
    let agent = WhatsappAgent::find(id)
        .await?
        .ok_or_else(|| laravel::abort(404))?;
    let config = config();
    let page = RedirectPage {
        t: config.messages(),
        lang: config.locale.replace('_', "-"),
        whatsapp_url: agent.whatsapp_url(),
        avatar: agent.avatar(&config).await?,
        redirect_icon: config.icons.redirect.clone().unwrap_or_else(|| {
            laravel::url::vendor_asset(NAMESPACE, "images/whatsapp-icon-redirect.png")
        }),
        agent,
        config: &config,
    };
    Ok(view(format!("{NAMESPACE}::redirect"), page))
}

/// One entry of `GET /api/whatsapps`.
#[derive(Debug, Serialize, serde::Deserialize, PartialEq, Eq)]
pub struct AgentJson {
    pub id: i64,
    pub name: String,
    pub image_url: Option<String>,
    pub phone: String,
    pub link: String,
}

/// `GET /api/whatsapps?token=..`: the active agents. `403` unless `token` matches
/// `WHATSAPP_KEY` (always `403` without a key).
///
/// # Errors
///
/// As above, or when the database fails.
pub async fn agents(request: Request) -> laravel::Result<Json<Vec<AgentJson>>> {
    let key = config().key;
    let token = form_urlencoded::parse(request.uri().query().unwrap_or_default().as_bytes())
        .find(|(k, _)| k == "token")
        .map(|(_, v)| v.into_owned());
    if key.is_empty() || !token.is_some_and(|t| constant_time_eq(t.as_bytes(), key.as_bytes())) {
        return Err(laravel::abort(403));
    }
    let mut list = Vec::new();
    for agent in WhatsappAgent::all_active().await? {
        list.push(AgentJson {
            image_url: agent.image_url().await?,
            link: agent.link()?,
            id: agent.id,
            name: agent.name,
            phone: agent.phone,
        });
    }
    Ok(Json(list))
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// Registers the config, migration, views, assets and two routes without middleware groups:
/// `GET /api/whatsapps` and the signed `GET /whatsapp-widget/redirect/{whatsapp_agent}`.
pub struct WhatsappWidgetServiceProvider;

impl ServiceProvider for WhatsappWidgetServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        let d = WhatsappWidgetConfig::default();
        config.set(WhatsappWidgetConfig {
            audio: env.get("WHATSAPP_WIDGET_AUDIO").unwrap_or(d.audio),
            play_audio_daily: env
                .get("WHATSAPP_WIDGET_PLAY_AUDIO_DAILY")
                .unwrap_or(d.play_audio_daily),
            disk: env.get("WHATSAPP_WIDGET_DISK").unwrap_or(d.disk),
            url: env.get("APP_URL").unwrap_or(d.url),
            name: env.get("APP_NAME").unwrap_or(d.name),
            key: env.get("WHATSAPP_KEY").unwrap_or_default(),
            locale: env.get("WHATSAPP_WIDGET_LOCALE").unwrap_or(d.locale),
            position: env.get("WHATSAPP_WIDGET_POSITION").unwrap_or(d.position),
            when_closed: env.get("WHATSAPP_WIDGET_WHEN_CLOSED"),
            ..d
        });
    }

    fn register(&self, app: &mut Registrar) {
        app.migrations().add(migrations());
        app.views()
            .namespace(NAMESPACE, laravel::embed!("resources/views"));
        app.routing().assets(NAMESPACE, laravel::embed!("public"));
        app.routing().routes(|router| {
            router.get("/api/whatsapps", agents);
            router
                .get("/whatsapp-widget/redirect/{whatsapp_agent}", redirect)
                .middleware(ValidateSignature);
        });
    }
}

laravel::db::migrations!(fn migrations = "database/migrations");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constant_time() {
        assert!(constant_time_eq(b"abc", b"abc"));
        assert!(!constant_time_eq(b"abc", b"abd") && !constant_time_eq(b"ab", b"abc"));
    }
}
