//! Turning the guild site's error responses into messages a player can act
//! on (docs/FOREVER_PLAN.md, Launcher, step 4).
//!
//! Before, every failure was just "HTTP 422 while syncing guild roster": the
//! body that says *what* was wrong was thrown away, so a roster refused over
//! one malformed event log row looked the same as a server outage.

use reqwest::{Response, StatusCode};

/// Prefix of the error an expired / revoked Discord sign-in produces. The
/// frontend looks for it to mark the app signed out and offer to sign in
/// again (store.ts, isSignedOutError).
pub const SIGNED_OUT_PREFIX: &str = "signed-out: ";

/// What Sanctum answers for a missing or revoked bearer token. The launcher
/// API-key middleware answers 401 too, but with {"error": "Unauthorized"} -
/// that one is a bad build, not a bad sign-in, and must not sign anyone out.
const SANCTUM_UNAUTHENTICATED: &str = "Unauthenticated.";

/// Longest server text quoted in an error.
const MAX_DETAIL: usize = 300;

/// Ok(resp) for a 2xx response. Otherwise reads the body and returns an
/// error naming `what` failed and why. A Sanctum 401 also forgets the stored
/// Discord token, since it can never work again.
pub async fn ensure_ok(resp: Response, what: &str) -> Result<Response, String> {
    let status = resp.status();
    if status.is_success() {
        return Ok(resp);
    }
    let body = resp.text().await.unwrap_or_default();
    let message = describe(status, &body, what);
    if message.starts_with(SIGNED_OUT_PREFIX) {
        crate::keychain::delete_token();
    }
    Err(message)
}

/// The readable error for a failed response (no I/O, so it's testable).
pub fn describe(status: StatusCode, body: &str, what: &str) -> String {
    let json: Option<serde_json::Value> = serde_json::from_str(body).ok();
    let field = |key: &str| {
        json.as_ref()
            .and_then(|j| j.get(key))
            .and_then(|v| v.as_str())
            .map(str::to_string)
    };
    let message = field("message");

    if status == StatusCode::UNAUTHORIZED {
        if message.as_deref() == Some(SANCTUM_UNAUTHENTICATED) {
            return format!(
                "{SIGNED_OUT_PREFIX}your Discord sign-in has expired or was revoked - sign in again"
            );
        }
        return format!(
            "the guild site refused this app's API key while {what} - this build of SoT Companion needs updating, tell an officer"
        );
    }

    // Laravel validation: {"message": "...", "errors": {"field": ["why", ...]}}.
    // The first field's first reason is the useful part.
    let first_error = json
        .as_ref()
        .and_then(|j| j.get("errors"))
        .and_then(|e| e.as_object())
        .and_then(|errors| errors.iter().next())
        .and_then(|(key, reasons)| {
            let reason = reasons.as_array()?.first()?.as_str()?;
            Some(format!("{key}: {reason}"))
        });

    let detail = first_error
        .or(message)
        .or_else(|| field("error"))
        .or_else(|| {
            let text = body.trim();
            // An HTML error page says nothing useful in a status line.
            (!text.is_empty() && !text.starts_with('<')).then(|| text.to_string())
        });

    match detail {
        Some(d) => format!("HTTP {} while {what}: {}", status.as_u16(), shorten(&d)),
        None => format!("HTTP {} while {what}", status.as_u16()),
    }
}

/// An upload the site accepted only in part ({"status": "partial",
/// "failed": [names]}), as an error naming who failed. Ok for anything else.
pub fn check_partial(body: &serde_json::Value, what: &str) -> Result<(), String> {
    if body.get("status").and_then(|s| s.as_str()) != Some("partial") {
        return Ok(());
    }
    let failed: Vec<&str> = body
        .get("failed")
        .and_then(|f| f.as_array())
        .map(|names| names.iter().filter_map(|n| n.as_str()).collect())
        .unwrap_or_default();
    if failed.is_empty() {
        return Err(format!("the site accepted only part of the {what}"));
    }
    Err(format!(
        "the site accepted the {what}, but {} failed: {} - the site's app log has the reason",
        failed.len(),
        shorten(&failed.join(", "))
    ))
}

fn shorten(text: &str) -> String {
    if text.chars().count() <= MAX_DETAIL {
        return text.to_string();
    }
    let cut: String = text.chars().take(MAX_DETAIL).collect();
    format!("{cut}…")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_validation_error_names_the_field_and_the_reason() {
        let body = r#"{"message":"The eventLog.0.type field must be a string. (and 99 more errors)","errors":{"eventLog.0.type":["The eventLog.0.type field must be a string."]}}"#;
        assert_eq!(
            describe(StatusCode::UNPROCESSABLE_ENTITY, body, "syncing guild roster"),
            "HTTP 422 while syncing guild roster: eventLog.0.type: The eventLog.0.type field must be a string."
        );
    }

    #[test]
    fn an_expired_sign_in_is_marked_signed_out() {
        let message = describe(StatusCode::UNAUTHORIZED, r#"{"message":"Unauthenticated."}"#, "syncing character data");
        assert!(message.starts_with(SIGNED_OUT_PREFIX), "{message}");
    }

    #[test]
    fn a_refused_api_key_does_not_sign_anyone_out() {
        let message = describe(StatusCode::UNAUTHORIZED, r#"{"error":"Unauthorized"}"#, "fetching manifest");
        assert!(!message.starts_with(SIGNED_OUT_PREFIX), "{message}");
        assert!(message.contains("API key"), "{message}");
    }

    #[test]
    fn other_errors_quote_the_server_message_but_not_an_html_page() {
        assert_eq!(
            describe(StatusCode::FORBIDDEN, r#"{"message":"Only the guild master can upload the roster."}"#, "syncing guild roster"),
            "HTTP 403 while syncing guild roster: Only the guild master can upload the roster."
        );
        assert_eq!(
            describe(StatusCode::BAD_GATEWAY, "<html><body>502</body></html>", "syncing raid"),
            "HTTP 502 while syncing raid"
        );
    }

    #[test]
    fn a_partial_upload_is_an_error_naming_who_failed() {
        let ok = serde_json::json!({"status": "ok", "failed": []});
        assert!(check_partial(&ok, "guild roster").is_ok());

        let partial = serde_json::json!({"status": "partial", "failed": ["Blue Black", "Raw Zero"]});
        let message = check_partial(&partial, "guild roster").unwrap_err();
        assert!(message.contains("2 failed: Blue Black, Raw Zero"), "{message}");
    }
}
