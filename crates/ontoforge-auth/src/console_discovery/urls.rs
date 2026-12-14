use reqwest::Url;

pub(super) fn https(input: &str) -> Option<Url> {
    if input.len() > 4096
        || input.contains(['\\', '#'])
        || input.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        return None;
    }
    // The URL parser repairs missing/extra slashes and erases empty userinfo.
    let (scheme, rest) = input.split_once("://")?;
    let authority = rest.split(['/', '?']).next()?;
    if !scheme.eq_ignore_ascii_case("https") || authority.is_empty() || authority.contains('@') {
        return None;
    }
    let url = Url::parse(input).ok()?;
    url.has_host().then_some(url)
}

pub(super) fn endpoint_origins(issuer: Url, extra: &[&str]) -> Option<Vec<Url>> {
    if extra.len() > 64 {
        return None;
    }
    let mut origins = vec![issuer];
    for input in extra {
        let url = https(input)?;
        let (_, rest) = input.split_once("://")?;
        // Check raw suffix before parser path normalization.
        if let Some(index) = rest.find(['/', '?'])
            && &rest[index..] != "/"
        {
            return None;
        }
        origins.push(url);
    }
    Some(origins)
}
