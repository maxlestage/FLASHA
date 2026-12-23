//! Le site installable comme une application : le manifeste, le service worker (`sw.js`)
//! et les balises qui les relient à chaque page. Les adresses partent de la racine :
//! l'export les place derrière le chemin de base.

use std::path::Path;
use std::sync::LazyLock;

use paquets::active::pwa::{Manifest, register_script, version};
use paquets::prelude::*;
use paquets::vitesse::Response;

/// Le papier, le jour et dans la chambre noire (voir `public/flasha.css`).
const PAPER: &str = "#F2ECE1";
const PAPER_DARK: &str = "#100E0C";

/// La feuille de styles, avec son empreinte : des styles modifiés ont une autre adresse, et
/// une page neuve ne reçoit jamais les anciens, gardés par le navigateur.
pub static STYLESHEET: LazyLock<String> = LazyLock::new(|| {
    format!(
        "/flasha.css?v={}",
        version([include_bytes!("../public/flasha.css")])
    )
});

/// Le manifeste : nom, icônes, couleurs, captures et raccourcis (que le module `pwa`
/// d'Active ne connaît pas encore).
pub fn manifest() -> String {
    let base = Manifest::new("FLASHA")
        .short_name("FLASHA")
        .description("L'appli photo où chaque instant se révèle.")
        .id("/")
        .start_url("/")
        .scope("/")
        .display("standalone")
        .orientation("portrait")
        .lang("fr")
        .theme_color(PAPER)
        .background_color(PAPER)
        .categories(["photo", "social"])
        .icon("/icons/icon-192.png", "192x192", "image/png")
        .icon("/icons/icon-512.png", "512x512", "image/png")
        .maskable_icon("/icons/icon-maskable-512.png", "512x512", "image/png")
        .to_json();
    let shot = |form: &str, sizes: &str, label: &str| {
        json!({
            "src": format!("/screenshots/{form}.webp"),
            "sizes": sizes,
            "type": "image/webp",
            "form_factor": form,
            "label": label,
        })
    };
    let shortcut = |name: &str, url: &str| {
        json!({
            "name": name,
            "url": url,
            "icons": [{ "src": "/icons/icon-192.png", "sizes": "192x192", "type": "image/png" }],
        })
    };
    let mut manifest: paquets::serde_json::Value =
        paquets::serde_json::from_str(&base).unwrap_or_default();
    manifest["dir"] = json!("ltr");
    manifest["screenshots"] = json!([
        shot("narrow", "780x1688", "FLASHA sur un téléphone"),
        shot("wide", "1280x800", "FLASHA sur un ordinateur"),
    ]);
    manifest["shortcuts"] = json!([
        shortcut("La chambre", "/#camera"),
        shortcut("La Planche", "/#planche"),
        shortcut("Partager FLASHA", "/#partager"),
    ]);
    manifest.to_string()
}

/// Les balises de chaque page : le manifeste, les couleurs, l'icône, et l'inscription du
/// service worker (un script en ligne, que Paquets autorise par son empreinte).
pub fn head_tags() -> String {
    format!(
        r#"<link rel="manifest" href="/manifest.webmanifest"/><meta name="theme-color" media="(prefers-color-scheme: light)" content="{PAPER}"/><meta name="theme-color" media="(prefers-color-scheme: dark)" content="{PAPER_DARK}"/><meta name="mobile-web-app-capable" content="yes"/><meta name="apple-mobile-web-app-capable" content="yes"/><meta name="apple-mobile-web-app-title" content="FLASHA"/><link rel="apple-touch-icon" href="/icons/apple-touch-icon.png"/><script>{}</script>"#,
        register_script("/sw.js")
    )
}

/// Le service worker, avec la liste de ce qu'il garde dès la première visite. `version`
/// change avec le site : le nouveau cache remplace alors l'ancien.
pub fn worker(version: &str) -> String {
    let mut precache = vec![
        "/",
        super::OFFLINE,
        "/manifest.webmanifest",
        STYLESHEET.as_str(),
        "/favicon.svg",
        "/icons/icon-192.png",
        "/icons/apple-touch-icon.png",
        "/fonts/fraunces-normal-400-900.woff2",
        "/fonts/fraunces-italic-400-900.woff2",
        "/fonts/instrument-sans-normal-400-700.woff2",
        "/fonts/jetbrains-mono-normal-500.woff2",
    ];
    precache.extend(
        ["/pkg/flasha.js", "/pkg/flasha_bg.wasm"]
            .into_iter()
            .filter(|file| Path::new(file.trim_start_matches('/')).is_file()),
    );
    include_str!("sw.js")
        .replace("__VERSION__", version)
        .replace("__BASE__", &json!("/").to_string())
        .replace("__PRECACHE__", &json!(precache).to_string())
        .replace(
            "__NETWORK_ONLY__",
            &json!(["/relay", "/health"]).to_string(),
        )
        .replace("__OFFLINE__", &json!(super::OFFLINE).to_string())
}

/// La version du site servi par le serveur : ses pages, son manifeste, ses styles et les
/// îlots.
fn server_version() -> String {
    let mut parts = vec![
        manifest().into_bytes(),
        include_bytes!("main.rs").to_vec(),
        include_bytes!("content.rs").to_vec(),
        include_bytes!("../public/flasha.css").to_vec(),
    ];
    for file in ["pkg/flasha.js", "pkg/flasha_bg.wasm"] {
        parts.extend(std::fs::read(file));
    }
    version(&parts)
}

/// `/manifest.webmanifest` et `/sw.js`, à la racine : leur dossier est leur portée.
pub fn routes(app: &mut App) {
    let files = [
        (
            "/manifest.webmanifest",
            "application/manifest+json",
            manifest(),
        ),
        (
            "/sw.js",
            "text/javascript; charset=utf-8",
            worker(&server_version()),
        ),
    ];
    for (path, kind, body) in files {
        app.get(path, move |_| {
            let body = body.clone();
            async move {
                Response::new()
                    .header("content-type", kind)
                    .header("cache-control", "no-cache")
                    .send(body)
            }
        });
    }
}
