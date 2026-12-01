//! Zero-dependency external URL validation for Pass 1 `InlineSpec::Link`.

use std::net::Ipv6Addr;

use crate::error::F10Error;

/// Validates `http://`, `https://`, and `mailto:` external link targets.
///
/// Control characters must be checked by the caller before invoking this function.
pub(super) fn validate_external_url(href: &str, ast_path: &str) -> Result<(), F10Error> {
    if href.is_empty() {
        return Err(invalid_url(ast_path, href, "URL must not be empty"));
    }
    if href.chars().any(char::is_whitespace) {
        return Err(invalid_url(
            ast_path,
            href,
            "URL must not contain whitespace",
        ));
    }

    if let Some(rest) = strip_ascii_prefix_ignore_case(href, "http://")
        .or_else(|| strip_ascii_prefix_ignore_case(href, "https://"))
    {
        return validate_http_authority(rest, href, ast_path);
    }

    if let Some(rest) = strip_ascii_prefix_ignore_case(href, "mailto:") {
        return validate_mailto(rest, href, ast_path);
    }

    Err(invalid_url(
        ast_path,
        href,
        "unsupported link target; expected http://, https://, mailto:, or #pageId",
    ))
}

fn validate_http_authority(rest: &str, href: &str, ast_path: &str) -> Result<(), F10Error> {
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    if authority.is_empty() {
        return Err(invalid_url(
            ast_path,
            href,
            "HTTP(S) URL requires a non-empty host",
        ));
    }

    if let Some(after_open) = authority.strip_prefix('[') {
        let Some((ipv6_str, remainder)) = after_open.split_once(']') else {
            return Err(invalid_url(
                ast_path,
                href,
                "unterminated IPv6 host literal",
            ));
        };
        if ipv6_str.parse::<Ipv6Addr>().is_err() {
            return Err(invalid_url(ast_path, href, "invalid IPv6 host literal"));
        }
        if remainder.is_empty() {
            return Ok(());
        }
        let Some(port_str) = remainder.strip_prefix(':') else {
            return Err(invalid_url(
                ast_path,
                href,
                "unexpected characters after IPv6 host literal",
            ));
        };
        return validate_port(port_str, href, ast_path);
    }

    if authority.contains('[') || authority.contains(']') {
        return Err(invalid_url(ast_path, href, "unexpected bracket in host"));
    }

    let (host, port_opt) = match authority.split_once(':') {
        Some((host, port)) => (host, Some(port)),
        None => (authority, None),
    };

    if host.is_empty() {
        return Err(invalid_url(
            ast_path,
            href,
            "HTTP(S) URL requires a non-empty host",
        ));
    }
    if has_forbidden_host_char(host) {
        return Err(invalid_url(ast_path, href, "invalid character in host"));
    }
    if host.starts_with('.') || host.contains("..") {
        return Err(invalid_url(
            ast_path,
            href,
            "host must not start with '.' or contain empty labels",
        ));
    }

    if let Some(port_str) = port_opt {
        validate_port(port_str, href, ast_path)?;
    }
    Ok(())
}

fn validate_port(port_str: &str, href: &str, ast_path: &str) -> Result<(), F10Error> {
    if port_str.is_empty()
        || !port_str.bytes().all(|byte| byte.is_ascii_digit())
        || port_str.parse::<u16>().is_err()
    {
        return Err(invalid_url(
            ast_path,
            href,
            "port must be an unsigned 16-bit integer",
        ));
    }
    Ok(())
}

fn validate_mailto(rest: &str, href: &str, ast_path: &str) -> Result<(), F10Error> {
    let address = rest.split_once('?').map_or(rest, |(addr, _query)| addr);
    if address.contains('#') {
        return Err(invalid_url(
            ast_path,
            href,
            "mailto address must not contain '#'",
        ));
    }
    let Some((local, domain)) = address.split_once('@') else {
        return Err(invalid_url(
            ast_path,
            href,
            "mailto URL must contain `local@domain`",
        ));
    };
    if domain.contains('@') {
        return Err(invalid_url(
            ast_path,
            href,
            "mailto URL must contain a single '@'",
        ));
    }
    if local.is_empty() {
        return Err(invalid_url(
            ast_path,
            href,
            "mailto local part must not be empty",
        ));
    }
    if domain.is_empty() {
        return Err(invalid_url(
            ast_path,
            href,
            "mailto domain must not be empty",
        ));
    }
    if has_forbidden_host_char(domain) {
        return Err(invalid_url(
            ast_path,
            href,
            "mailto domain contains invalid character",
        ));
    }
    if domain.starts_with('.') || domain.ends_with('.') || domain.split('.').any(str::is_empty) {
        return Err(invalid_url(
            ast_path,
            href,
            "mailto domain must not have leading/trailing dots or empty labels",
        ));
    }
    Ok(())
}

fn has_forbidden_host_char(host: &str) -> bool {
    host.chars().any(|ch| {
        matches!(
            ch,
            '@' | '\\' | '<' | '>' | '"' | '`' | '{' | '}' | '|' | '^' | ':' | '[' | ']' | '/'
        )
    })
}

fn strip_ascii_prefix_ignore_case<'a>(input: &'a str, prefix: &str) -> Option<&'a str> {
    let head = input.get(..prefix.len())?;
    head.eq_ignore_ascii_case(prefix)
        .then(|| input.get(prefix.len()..))
        .flatten()
}

fn invalid_url(ast_path: &str, href: &str, reason: &str) -> F10Error {
    F10Error::InvalidLinkUrl {
        ast_path: ast_path.to_owned(),
        href: href.to_owned(),
        reason: reason.to_owned(),
    }
}
