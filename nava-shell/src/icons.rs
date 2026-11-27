//! Nava icon set: 1.5pt stroke on a 24 grid (UI glyphs) and glass app tiles (dock).
//! Rendered from SVG at 2x for crisp HiDPI output.

use gtk::{gdk, gdk_pixbuf, prelude::*};

const UI: &[(&str, &str)] = &[
    ("wifi", r#"<path d="M2.5 9a14 14 0 0 1 19 0M5.5 12.3a9.5 9.5 0 0 1 13 0M8.6 15.6a5 5 0 0 1 6.8 0"/><circle cx="12" cy="19" r="1.1" fill="C" stroke="none"/>"#),
    ("volume", r#"<path d="M4 9.5h3l4.5-4v13L7 14.5H4z"/><path d="M15 9a4 4 0 0 1 0 6M17.6 6.6a7.5 7.5 0 0 1 0 10.8"/>"#),
    ("volume-low", r#"<path d="M4 9.5h3l4.5-4v13L7 14.5H4z"/><path d="M15 9a4 4 0 0 1 0 6"/>"#),
    ("bluetooth", r#"<path d="M7 7l10 10-5 4V3l5 4L7 17"/>"#),
    ("moon", r#"<path d="M20 14.5A8 8 0 0 1 9.5 4a8 8 0 1 0 10.5 10.5z"/>"#),
    ("sun", r#"<circle cx="12" cy="12" r="4"/><path d="M12 2.5v2M12 19.5v2M2.5 12h2M19.5 12h2M5.3 5.3l1.4 1.4M17.3 17.3l1.4 1.4M5.3 18.7l1.4-1.4M17.3 6.7l1.4-1.4"/>"#),
    ("display", r#"<rect x="3" y="4" width="18" height="12" rx="2"/><path d="M9 20h6M12 16v4"/>"#),
    ("gear", r#"<circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.7 1.7 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-1.8-.3 1.7 1.7 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.1a1.7 1.7 0 0 0-1.1-1.5 1.7 1.7 0 0 0-1.8.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0 .3-1.8 1.7 1.7 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.1a1.7 1.7 0 0 0 1.5-1.1 1.7 1.7 0 0 0-.3-1.8l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.8.3H9a1.7 1.7 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.1a1.7 1.7 0 0 0 1 1.5 1.7 1.7 0 0 0 1.8-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.8V9a1.7 1.7 0 0 0 1.5 1H21a2 2 0 1 1 0 4h-.1a1.7 1.7 0 0 0-1.5 1z"/>"#),
    ("search", r#"<circle cx="11" cy="11" r="6.5"/><path d="M16 16l4.5 4.5"/>"#),
    ("lock", r#"<rect x="5" y="11" width="14" height="10" rx="2.5"/><path d="M8 11V8a4 4 0 0 1 8 0v3"/>"#),
    ("power", r#"<path d="M12 3v9"/><path d="M6.3 6.3a8 8 0 1 0 11.4 0"/>"#),
    ("logout", r#"<path d="M15 4h3a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2h-3M10 16l-4-4 4-4M6 12h10"/>"#),
    ("restart", r#"<path d="M20 12a8 8 0 1 1-2.3-5.7M20 4v4h-4"/>"#),
    ("keyboard", r#"<rect x="2.5" y="6" width="19" height="12" rx="2"/><path d="M6 10h.01M10 10h.01M14 10h.01M18 10h.01M7 14h10"/>"#),
    ("palette", r#"<path d="M12 3a9 9 0 1 0 0 18c1.1 0 1.6-.9 1.2-1.8-.5-1-.1-2.2 1.1-2.2H17a4 4 0 0 0 4-4c0-5-4-10-9-10z"/><circle cx="7.5" cy="11" r="1"/><circle cx="10.5" cy="7" r="1"/><circle cx="15" cy="7.5" r="1"/>"#),
    ("image", r#"<rect x="3" y="4" width="18" height="16" rx="3"/><path d="M3 16l5-5 4 4 3-3 6 6"/><circle cx="15.5" cy="8.5" r="1.5"/>"#),
    ("info", r#"<circle cx="12" cy="12" r="9"/><path d="M12 11v5M12 8h.01"/>"#),
    ("package", r#"<path d="M12 3l8 4.5v9L12 21l-8-4.5v-9z"/><path d="M4 7.5l8 4.5 8-4.5M12 12v9"/>"#),
    ("check", r#"<path d="M5 12.5l4.5 4.5L19 7.5"/>"#),
];

pub fn ui_svg(name: &str, color: &str) -> String {
    let body = UI.iter().find(|(n, _)| *n == name).map(|(_, b)| *b).unwrap_or("");
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="{color}" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">{}</svg>"#,
        body.replace("\"C\"", &format!("\"{color}\""))
    )
}

fn tile(bg: &str, body: &str) -> String {
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><defs>{bg}<linearGradient id="hl" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fff" stop-opacity=".55"/><stop offset=".5" stop-color="#fff" stop-opacity="0"/></linearGradient></defs><rect x="2" y="2" width="60" height="60" rx="15" fill="url(#bg)"/>{body}<rect x="2" y="2" width="60" height="30" rx="15" fill="url(#hl)" opacity=".5"/><rect x="2.5" y="2.5" width="59" height="59" rx="14.5" fill="none" stroke="#fff" stroke-opacity=".7"/></svg>"##
    )
}

fn grad(a: &str, b: &str) -> String {
    format!(r#"<linearGradient id="bg" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{a}"/><stop offset="1" stop-color="{b}"/></linearGradient>"#)
}

pub fn app_svg(name: &str, day: u32) -> String {
    let w = r##"fill="none" stroke="#fff" stroke-width="3" stroke-linecap="round" stroke-linejoin="round""##;
    match name {
        "files" => tile(&grad("#8eaaf7", "#5f7fe6"), &format!(r#"<path {w} d="M16 22a3 3 0 0 1 3-3h8l4 4h14a3 3 0 0 1 3 3v15a3 3 0 0 1-3 3H19a3 3 0 0 1-3-3z"/>"#)),
        "browser" => tile(&grad("#ffffff", "#eef1fb"), r##"<g fill="none" stroke="#6a84ea" stroke-width="2.6"><circle cx="32" cy="32" r="14"/><ellipse cx="32" cy="32" rx="6" ry="14"/><path d="M18 32h28M20 25h24M20 39h24"/></g>"##),
        "mail" => tile(&grad("#8fb0f8", "#5f86ea"), &format!(r#"<rect {w} x="15" y="20" width="34" height="24" rx="4"/><path {w} d="M16 22l16 12 16-12"/>"#)),
        "calendar" => tile(
            &grad("#ffffff", "#f3f4fa"),
            &format!(
                r##"<path d="M2 17V17a15 15 0 0 1 15-15h30a15 15 0 0 1 15 15v0z" fill="#f06a6a"/><rect x="2" y="15" width="60" height="4" fill="#f06a6a"/><text x="32" y="48" text-anchor="middle" font-family="Inter, sans-serif" font-weight="600" font-size="24" fill="#1e2235">{day}</text>"##
            ),
        ),
        "photos" => tile(
            r##"<linearGradient id="bg" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#cfdcfb"/><stop offset=".6" stop-color="#e1d6f5"/><stop offset="1" stop-color="#f6d6e4"/></linearGradient><linearGradient id="m1" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#a9b9f4"/><stop offset="1" stop-color="#6b86e8"/></linearGradient>"##,
            r##"<path d="M26 62c4-20 8-34 14-40 4-4 8-1 11 6 4 10 7 22 11 34z" fill="#c8b5ec" stroke="#fff" stroke-opacity=".8"/><path d="M4 62c4-12 9-22 14-28 4-5 9-4 12 1 4 7 8 17 11 27z" fill="url(#m1)" stroke="#fff" stroke-opacity=".9"/>"##,
        ),
        "terminal" => tile(&grad("#2c3150", "#1d2033"), r##"<path d="M20 25l8 7-8 7M32 40h12" fill="none" stroke="#fff" stroke-width="3" stroke-linecap="round" stroke-linejoin="round"/>"##),
        "settings" => tile(&grad("#c9cdd8", "#9ca2b3"), r##"<g fill="none" stroke="#fff" stroke-width="3"><circle cx="32" cy="32" r="6"/><circle cx="32" cy="32" r="14" stroke-dasharray="5.5 5.5"/></g>"##),
        "editor" => tile(&grad("#c7b6f6", "#9580e6"), &format!(r#"<path {w} d="M22 42l2-8 16-16 6 6-16 16zM36 22l6 6"/>"#)),
        "trash" => tile(&grad("#ffffff", "#eef0f6"), r##"<g fill="none" stroke="#8a90a6" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round"><path d="M20 22h24M28 22v-3h8v3M23 22l2 22h14l2-22M29 28v11M35 28v11"/></g>"##),
        _ => tile(&grad("#e5e8f5", "#c9cde0"), ""),
    }
}

#[allow(deprecated)]
pub fn texture(svg: &str, px: i32) -> Option<gdk::Texture> {
    let loader = gdk_pixbuf::PixbufLoader::with_type("svg").ok()?;
    loader.set_size(px * 2, px * 2);
    loader.write(svg.as_bytes()).ok()?;
    loader.close().ok()?;
    let pb = loader.pixbuf()?;
    Some(gdk::Texture::for_pixbuf(&pb))
}

pub fn image_from_svg(svg: &str, px: i32) -> gtk::Image {
    let img = match texture(svg, px) {
        Some(t) => gtk::Image::from_paintable(Some(&t)),
        None => gtk::Image::new(),
    };
    img.set_pixel_size(px);
    img
}

pub fn ui(name: &str, px: i32, color: &str) -> gtk::Image {
    image_from_svg(&ui_svg(name, color), px)
}

pub fn app(name: &str, px: i32) -> gtk::Image {
    let day = gtk::glib::DateTime::now_local().map(|d| d.day_of_month() as u32).unwrap_or(1);
    image_from_svg(&app_svg(name, day), px)
}

pub const INK: &str = "#1e2235";
pub const WHITE: &str = "#ffffff";
