![Laravel Rust WhatsApp Widget](banners/laravel-rust-whatsapp-widget.png)

# Laravel Rust WhatsApp Widget

[![Release](https://img.shields.io/github/v/release/jeffersongoncalves/laravel-rust-whatsapp-widget?style=flat-square)](https://github.com/jeffersongoncalves/laravel-rust-whatsapp-widget/releases)
[![Tests](https://img.shields.io/github/actions/workflow/status/jeffersongoncalves/laravel-rust-whatsapp-widget/tests.yml?branch=main&label=tests&style=flat-square)](https://github.com/jeffersongoncalves/laravel-rust-whatsapp-widget/actions/workflows/tests.yml)
[![License](https://img.shields.io/github/license/jeffersongoncalves/laravel-rust-whatsapp-widget?style=flat-square)](LICENSE.md)

A floating WhatsApp contact widget for [Laravel for Rust](https://laravel.com/rust):

- **Agents** in a `whatsapp_agents` table (name, phone, optional pre-filled message and image); only active agents show up.
- **Widget** views with the bundled CSS, JS, icons and notification sound (once a day or on every page), left or right, every color configurable.
- **Signed redirect page** per agent: a short loading screen that forwards to `wa.me/<phone>?text=..`. Tampered or unsigned links get `403`.
- **Agents API**: `GET /api/whatsapps?token=..` lists the active agents as JSON, protected by `WHATSAPP_KEY`.
- **18 locales** (ar, cs, de, en, es, fa, fr, he, id, it, ja, nl, pl, pt, pt_BR, pt_PT, sk, tr), with fallback to the language and then to `en`.
- **Open hours hook**: hide the widget, or show it with the agents offline and a status line, while your hook reports closed.

Rust port of [jeffersongoncalves/laravel-whatsapp-widget](https://github.com/jeffersongoncalves/laravel-whatsapp-widget).

> Laravel for Rust is in beta (0.x). This crate follows it and may break with it until 1.0.

## Installation

```toml
[dependencies]
laravel-rust-whatsapp-widget = { git = "https://github.com/jeffersongoncalves/laravel-rust-whatsapp-widget" }
```

```rust
providers.add(laravel_rust_whatsapp_widget::WhatsappWidgetServiceProvider);
```

The provider registers the `whatsapp_agents` migration, the `whatsapp-widget::*` views, the assets under `/vendor/whatsapp-widget/` and two routes without middleware groups: `GET /api/whatsapps` and the signed `GET /whatsapp-widget/redirect/{whatsapp_agent}`. Run the app's migrations. Signed links need `APP_KEY`.

| Env | Default | |
|---|---|---|
| `WHATSAPP_KEY` | empty | Token for `/api/whatsapps`; empty = always `403` |
| `WHATSAPP_WIDGET_AUDIO` | `true` | Play the notification sound |
| `WHATSAPP_WIDGET_PLAY_AUDIO_DAILY` | `true` | Once a day instead of on every page |
| `WHATSAPP_WIDGET_DISK` | `public` | Disk holding agent images (needs public URLs) |
| `WHATSAPP_WIDGET_LOCALE` | `en` | Widget language (`pt-BR` and `pt_BR` both work) |
| `WHATSAPP_WIDGET_POSITION` | `right` | `right` or `left` |
| `WHATSAPP_WIDGET_WHEN_CLOSED` | empty | `hide` or `closed`, see open hours below |
| `APP_NAME` | `Laravel App` | Widget header |
| `APP_URL` | `http://localhost` | `ref` parameter of agent links |

Colors, icons and the open-hours hook live in `WhatsappWidgetConfig`:

```rust
use laravel_rust_whatsapp_widget::WhatsappWidgetConfig;

.with_config(|config, _| {
    let widget = config.section_mut::<WhatsappWidgetConfig>();
    widget.colors.primary = "#25d366".into();
    widget.redirect.accent = "#25d366".into();
    widget.icons.trigger = Some("https://cdn.example.com/chat.svg".into());
    widget.closed = Some(|| (!is_open_now()).then(|| "Closed · opens Monday at 09:00".into()));
})
```

## Usage

Render the widget in your layout: `head()` in `<head>`, `widget()` before `</body>`.

```rust
use laravel_rust_whatsapp_widget::{head, widget};

pub async fn home() -> laravel::Result<View> {
    Ok(view("home", ())
        .with_html("whatsapp_head", head()?)
        .with_html("whatsapp_widget", widget().await?))
}
```

```html
<head>{{ whatsapp_head }}</head>
<body>... {{ whatsapp_widget }}</body>
```

Manage agents with the model:

```rust
use laravel::model::create;
use laravel_rust_whatsapp_widget::WhatsappAgent;

create!(WhatsappAgent {
    active: true,
    name: "Ana",
    phone: "+5511999999999",
    text: Some("Hi! I came from the website".to_owned()),
    image: Some("agents/ana.png".to_owned()),   // path on WHATSAPP_WIDGET_DISK
}).await?;

let agent = WhatsappAgent::all_active().await?.remove(0);
agent.link()?;              // signed redirect URL
agent.whatsapp_url();       // https://wa.me/5511999999999?text=Hi%21+I+came+...
agent.image_url().await?;   // public URL of the image, if any
```

`GET /api/whatsapps?token=<WHATSAPP_KEY>` returns `[{"id", "name", "image_url", "phone", "link"}]`.

Override a view by placing it at `resources/views/vendor/whatsapp-widget/{head,body,redirect,styles}.html`, or an asset under `public/vendor/whatsapp-widget/`. The texts are in `LOCALES` (`translate(locale)`); unknown locales fall back to the language, then to `en`. To change a text, override the view.

Inline scripts and styles carry the request's CSP nonce when the app sets one (`laravel::view::use_csp_nonce`).

## Differences from the PHP package

- Open hours: PHP auto-detects `laravel-open-hours`; here you pass a `closed` hook.
- `head()`/`widget()` return HTML for your layout instead of Blade `@include`s; there is no Vite build step, the built assets are embedded in the crate.
- `widget()` and the API return an error (`500`) when an agent image's disk has no public URL; PHP would throw too.

## Errors

The redirect answers `403` for a missing or modified signature and `404` for an unknown agent. The API answers `403` for a missing or wrong token, or when `WHATSAPP_KEY` is empty.

## Testing

```bash
cargo test
```

## License

The MIT License (MIT). See [LICENSE](LICENSE.md).
