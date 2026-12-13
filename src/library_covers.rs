use crate::personal_library::{self as library, ContextData, Output};
use anyhow::{Result, ensure};
use std::collections::BTreeMap;

pub const ROOT: &str = "https://vibefy-neon.vercel.app/api/playlist-covers";
pub type Index = BTreeMap<String, String>;

pub fn valid(url: &str) -> bool {
    url.strip_prefix(ROOT)
        .and_then(|path| path.strip_prefix('/'))
        .is_some_and(|id| {
            id.len() == 48
                && id
                    .bytes()
                    .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
        })
}

pub fn key(source: &str, scope: &str, remote: Option<&str>) -> String {
    if source == library::liked_source(scope) {
        return "likes".into();
    }
    if let Some(id) = library::spotify_id(source) {
        return format!("spotify:{id}");
    }
    if let Ok(url) = crate::addons::playlist_url(source)
        && let Some((_, id)) = url.split_once("?list=")
    {
        return format!("youtube:{id}");
    }
    if let Some(id) = remote.filter(|id| !id.is_empty()) {
        return format!("youtube:{id}");
    }
    format!("local:{}", crate::listening_stats::fingerprint(source))
}

pub async fn exchange(
    context: &ContextData,
    scope: String,
    edit: Option<(String, bool)>,
    binding: Option<(String, String)>,
) -> Result<Output> {
    let mut body = match binding {
        Some((source, remote)) => serde_json::json!({"bind":source,"remote":remote}),
        None => serde_json::json!({}),
    };
    if let Some((playlist, remove)) = edit {
        body["playlist"] = playlist.into();
        body["image"] = if remove {
            serde_json::Value::Null
        } else {
            let Some(file) = rfd::AsyncFileDialog::new()
                .set_title("Choose playlist cover")
                .add_filter("Playlist artwork", &["jpg", "jpeg", "png", "webp"])
                .pick_file()
                .await
            else {
                return Ok(Output::Covers(None));
            };
            let path = file.path().to_owned();
            let cover = tokio::task::spawn_blocking(move || crate::playlist_cover::read(&path))
                .await?
                .map_err(anyhow::Error::msg)?;
            cover.encoded.to_string().into()
        };
    }
    let session = crate::music_accounts::youtube_session(&context.config, &context.proxy).await?;
    let (_, token) = session
        .stats_token(&context.proxy)
        .await?
        .ok_or_else(|| anyhow::anyhow!("Connect Google to sync playlist covers."))?;
    let (account, _) = session.identity(&context.proxy).await?;
    ensure!(
        crate::listening_stats::fingerprint(&account) == scope,
        "Account changed."
    );
    let reply = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .build()?
        .post(ROOT)
        .bearer_auth(token)
        .timeout(std::time::Duration::from_secs(30))
        .json(&body)
        .send()
        .await?;
    ensure!(
        reply.status().is_success(),
        "Cover sync failed. Your previous cover is unchanged."
    );
    let index = reply.json::<Index>().await?;
    ensure!(
        index.len() <= 400 && index.values().all(|s| valid(s)),
        "Invalid cover metadata"
    );
    Ok(Output::Covers(Some(index)))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn metadata_links_are_scoped() {
        let url = format!("{ROOT}/{}", "ab".repeat(24));
        assert!(valid(&url));
        assert!(!valid(&(url.clone() + "?key=1")));
        assert!(!valid(&url.replace("vercel.app", "vercel.app.invalid")));
        assert_eq!(
            key(
                "https://www.youtube.com/playlist?list=PLabcdefghijk",
                "scope",
                None
            ),
            "youtube:PLabcdefghijk"
        );
    }
}
