//! Keeps other sites from writing to Bode through an admin's browser.

/// Whether a request is a cross-site write that Bode must refuse.
///
/// A page on another site can POST to Bode without a preflight by sending its
/// JSON as `text/plain`, and so change the settings or wipe the contest.
/// Browsers always send `Origin` on such a POST: it is refused when it names
/// another host, unless the body is JSON, which a browser only sends
/// cross-site after a preflight that Bode never approves. cuproxy and curl
/// send no `Origin`.
pub fn is_cross_site_write(
    safe_method: bool,
    origin: Option<&str>,
    host: Option<&str>,
    content_type: Option<&str>,
) -> bool {
    let other_site = origin.is_some_and(|o| o.split_once("://").map(|(_, h)| h) != host);
    let json = content_type.is_some_and(|t| t.starts_with("application/json"));
    other_site && !json && !safe_method
}
