use reqwest::header::{ACCEPT, USER_AGENT};
use serde_json::Value;

/// One OAuth 2.0 identity provider, described by data so a new one is configuration
/// plus, at most, a field name.
#[derive(Clone, Debug)]
pub struct Provider {
    /// Used in URLs: `/auth/<id>/login`.
    pub id: String,
    /// Shown on the sign-in button.
    pub name: String,
    pub client_id: String,
    pub client_secret: String,
    pub auth_url: String,
    pub token_url: String,
    pub userinfo_url: String,
    pub scope: String,
    /// JSON field of the user info response that identifies the user for good.
    pub subject_field: String,
    /// Fields to try, in order, for a display name.
    pub name_fields: Vec<String>,
}

/// Who the provider says the user is.
#[derive(Debug, PartialEq)]
pub struct Identity {
    pub subject: String,
    pub display_name: String,
}

impl Provider {
    pub fn google(client_id: String, client_secret: String) -> Self {
        Self {
            id: "google".into(),
            name: "Google".into(),
            client_id,
            client_secret,
            auth_url: "https://accounts.google.com/o/oauth2/v2/auth".into(),
            token_url: "https://oauth2.googleapis.com/token".into(),
            userinfo_url: "https://openidconnect.googleapis.com/v1/userinfo".into(),
            scope: "openid profile".into(),
            subject_field: "sub".into(),
            name_fields: vec!["name".into()],
        }
    }

    pub fn github(client_id: String, client_secret: String) -> Self {
        Self {
            id: "github".into(),
            name: "GitHub".into(),
            client_id,
            client_secret,
            auth_url: "https://github.com/login/oauth/authorize".into(),
            token_url: "https://github.com/login/oauth/access_token".into(),
            userinfo_url: "https://api.github.com/user".into(),
            scope: "read:user".into(),
            subject_field: "id".into(),
            name_fields: vec!["name".into(), "login".into()],
        }
    }

    /// Where to send the browser to start signing in.
    pub fn authorize_url(&self, redirect_uri: &str, state: &str, challenge: &str) -> String {
        let params = [
            ("response_type", "code"),
            ("client_id", self.client_id.as_str()),
            ("redirect_uri", redirect_uri),
            ("scope", self.scope.as_str()),
            ("state", state),
            ("code_challenge", challenge),
            ("code_challenge_method", "S256"),
        ];
        match reqwest::Url::parse_with_params(&self.auth_url, params) {
            Ok(url) => url.to_string(),
            Err(_) => self.auth_url.clone(),
        }
    }

    /// Exchanges the authorization code and asks the provider who the user is.
    /// Errors are descriptions for the server log; they never contain secrets.
    pub async fn identify(
        &self,
        http: &reqwest::Client,
        code: &str,
        redirect_uri: &str,
        verifier: &str,
    ) -> Result<Identity, String> {
        let form = [
            ("grant_type", "authorization_code"),
            ("code", code),
            ("redirect_uri", redirect_uri),
            ("client_id", self.client_id.as_str()),
            ("client_secret", self.client_secret.as_str()),
            ("code_verifier", verifier),
        ];
        let token: Value = http
            .post(&self.token_url)
            .header(ACCEPT, "application/json")
            .form(&form)
            .send()
            .await
            .and_then(|response| response.error_for_status())
            .map_err(|e| format!("token request failed: {}", e.without_url()))?
            .json()
            .await
            .map_err(|e| format!("token response was not JSON: {}", e.without_url()))?;
        let access_token = token["access_token"].as_str().ok_or("token response had no access_token")?;

        let user: Value = http
            .get(&self.userinfo_url)
            .bearer_auth(access_token)
            .header(ACCEPT, "application/json")
            .header(USER_AGENT, "fightworld")
            .send()
            .await
            .and_then(|response| response.error_for_status())
            .map_err(|e| format!("user info request failed: {}", e.without_url()))?
            .json()
            .await
            .map_err(|e| format!("user info was not JSON: {}", e.without_url()))?;

        let subject = match &user[self.subject_field.as_str()] {
            Value::String(s) if !s.is_empty() => s.clone(),
            Value::Number(n) => n.to_string(),
            _ => return Err("user info had no subject".into()),
        };
        let display_name = self
            .name_fields
            .iter()
            .filter_map(|field| user[field.as_str()].as_str())
            .find(|name| !name.trim().is_empty())
            .unwrap_or("Adventurer")
            .to_string();
        Ok(Identity { subject, display_name })
    }
}
