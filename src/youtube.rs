//! Lecture des métadonnées d'une playlist YouTube.
//!
//! Le lien de la playlist suffit : l'identifiant (`list=…`) est extrait, puis la
//! liste des vidéos est obtenue en interrogeant **yt-dlp** en mode *à plat*
//! (`--flat-playlist --dump-single-json`), sans télécharger aucun média. Chaque
//! entrée devient une [`Track`] que le pipeline résout ensuite comme n'importe
//! quelle autre piste.
//!
//! Aucun contournement de protection : ce module ne lit que des métadonnées
//! publiques via un outil externe (yt-dlp) installé par l'utilisateur.

use std::time::Duration;

use crate::config::DEFAULT_YT_DLP_BINARY;
use crate::error::{Error, Result};
use crate::models::{Playlist, Track};
use crate::provider::yt_dlp;

/// Base d'une playlist YouTube.
pub const PLAYLIST_URL: &str = "https://www.youtube.com/playlist";

/// Délai maximal accordé au listage d'une playlist (les listes peuvent être
/// longues et yt-dlp pagine derrière).
pub const LIST_TIMEOUT: Duration = Duration::from_secs(180);

/// Binaire `yt-dlp` à utiliser : `YOUDROP_YTDLP` s'il est renseigné, sinon le
/// binaire par défaut du `PATH`.
pub fn binary_from_env() -> String {
    std::env::var("YOUDROP_YTDLP")
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| DEFAULT_YT_DLP_BINARY.to_string())
}

/// Extrait l'identifiant d'une playlist YouTube depuis un lien ou un identifiant brut.
///
/// Formats acceptés : `youtube.com/playlist?list=ID`, `youtube.com/watch?v=…&list=ID`,
/// `music.youtube.com/…?list=ID`, `youtu.be/…?list=ID` ou l'identifiant seul.
pub fn extract_playlist_id(input: &str) -> Result<String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(Error::InvalidPlaylistReference(input.to_string()));
    }

    // Identifiant brut (sans « / » ni « ? ») : la colonne « copier le lien » n'est
    // pas toujours utilisée.
    if !trimmed.contains('/') && !trimmed.contains('?') {
        return if is_playlist_id(trimmed) {
            Ok(trimmed.to_string())
        } else {
            Err(Error::InvalidPlaylistReference(input.to_string()))
        };
    }

    // Lien : on cherche le paramètre `list=` dans la chaîne de requête.
    for segment in trimmed.split(['?', '&', '#']) {
        if let Some(value) = segment.strip_prefix("list=") {
            let value = value.split('/').next().unwrap_or(value).trim();
            if is_playlist_id(value) {
                return Ok(value.to_string());
            }
        }
    }
    Err(Error::InvalidPlaylistReference(input.to_string()))
}

/// `true` si la chaîne ressemble à un identifiant de playlist YouTube.
fn is_playlist_id(id: &str) -> bool {
    let len = id.len();
    (12..=80).contains(&len)
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// Client de lecture des métadonnées de playlist YouTube (via yt-dlp).
#[derive(Debug, Clone)]
pub struct YouTubeClient {
    binary: String,
}

impl YouTubeClient {
    pub fn new(binary: impl Into<String>) -> Self {
        Self {
            binary: binary.into(),
        }
    }

    /// Client utilisant le binaire `yt-dlp` résolu depuis l'environnement.
    pub fn from_env() -> Self {
        Self::new(binary_from_env())
    }

    pub fn binary(&self) -> &str {
        &self.binary
    }

    /// Résout une playlist YouTube complète à partir de son lien (ou identifiant).
    pub async fn fetch_playlist(&self, reference: &str) -> Result<Playlist> {
        let id = extract_playlist_id(reference)?;
        let url = format!("{PLAYLIST_URL}?list={id}");

        // Listage *à plat* : une seule sortie JSON contenant le titre de la
        // playlist et toutes ses entrées, sans récupérer les formats vidéo.
        let args = [
            "--flat-playlist",
            "--dump-single-json",
            "--skip-download",
            "--no-warnings",
            "--ignore-errors",
            url.as_str(),
        ];

        let output = yt_dlp::run(&self.binary, &args, LIST_TIMEOUT).await?;
        if !output.status.success() {
            return Err(Error::ExternalCommand {
                command: format!("{} (playlist {id})", self.binary),
                code: output.status.code().unwrap_or(-1),
            });
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        parse_playlist_json(&stdout, &id)
    }
}

/// Parse la sortie `--dump-single-json` d'une playlist.
pub fn parse_playlist_json(stdout: &str, fallback_id: &str) -> Result<Playlist> {
    let value: serde_json::Value = serde_json::from_str(stdout.trim())?;

    let name = value
        .get("title")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|title| !title.is_empty())
        .unwrap_or(fallback_id)
        .to_string();

    let owner = value
        .get("uploader")
        .or_else(|| value.get("channel"))
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(str::to_string);

    let entries = value
        .get("entries")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();

    let mut tracks = Vec::with_capacity(entries.len());
    for entry in &entries {
        if let Some(track) = track_from_entry(entry, tracks.len() as u32 + 1) {
            tracks.push(track);
        }
    }

    if tracks.is_empty() {
        return Err(Error::EmptyPlaylist);
    }

    Ok(Playlist {
        id: fallback_id.to_string(),
        name,
        description: None,
        owner,
        cover_url: None,
        declared_track_count: Some(tracks.len() as u32),
        tracks,
    })
}

/// Convertit une entrée de playlist (mode « à plat ») en [`Track`].
///
/// Les entrées `null` (vidéos supprimées ou privées) ou sans titre sont ignorées.
fn track_from_entry(entry: &serde_json::Value, position: u32) -> Option<Track> {
    let title = entry.get("title").and_then(|v| v.as_str())?.trim();
    if title.is_empty() {
        return None;
    }

    let duration_ms = entry
        .get("duration")
        .and_then(|v| v.as_f64())
        .map(|seconds| (seconds.max(0.0) * 1000.0).round() as u64);

    Some(Track {
        position,
        title: title.to_string(),
        artists: extract_artists(entry),
        album: None,
        duration_ms,
        source_id: entry.get("id").and_then(|v| v.as_str()).map(str::to_string),
        ..Default::default()
    })
}

/// Nom de l'artiste ou de la chaîne d'une entrée de playlist.
fn extract_artists(entry: &serde_json::Value) -> Vec<String> {
    if let Some(array) = entry.get("artists").and_then(|v| v.as_array()) {
        let artists: Vec<String> = array
            .iter()
            .filter_map(|v| v.as_str())
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .map(str::to_string)
            .collect();
        if !artists.is_empty() {
            return artists;
        }
    }
    for key in ["artist", "uploader", "channel"] {
        if let Some(name) = entry.get(key).and_then(|v| v.as_str()) {
            let name = name.trim();
            if !name.is_empty() {
                return vec![name.to_string()];
            }
        }
    }
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_id_from_playlist_links() {
        let id = "PLw-VjHDlEOgvtnnnqWlTqByAtC7tXBg6D";
        for input in [
            format!("https://www.youtube.com/playlist?list={id}"),
            format!("https://www.youtube.com/watch?v=abc123&list={id}&index=2"),
            format!("https://music.youtube.com/playlist?list={id}"),
            format!("https://youtu.be/abc123?list={id}"),
            id.to_string(),
            format!("  {id}  "),
        ] {
            assert_eq!(extract_playlist_id(&input).unwrap(), id, "entrée: {input}");
        }
    }

    #[test]
    fn rejects_non_playlist_references() {
        for input in [
            "",
            "https://www.youtube.com/watch?v=abc123",
            "https://www.youtube.com/",
            "ceci n'est pas un lien",
            "https://open.spotify.com/playlist/37i9dQZF1DXcBWIGoYBM5M",
        ] {
            assert!(extract_playlist_id(input).is_err(), "entrée: {input}");
        }
    }

    #[test]
    fn parses_flat_playlist_json() {
        let json = r#"{
            "id": "PL123",
            "title": "Ma super playlist",
            "uploader": "Une chaîne",
            "entries": [
                {"id": "abc", "title": "Premier titre", "duration": 183.5, "channel": "Artiste A"},
                {"id": "def", "title": "Deuxième titre", "duration": 210, "uploader": "Artiste B"},
                null,
                {"title": "   "}
            ]
        }"#;
        let playlist = parse_playlist_json(json, "PL123").expect("playlist attendue");
        assert_eq!(playlist.name, "Ma super playlist");
        assert_eq!(playlist.owner.as_deref(), Some("Une chaîne"));
        assert_eq!(playlist.tracks.len(), 2);
        assert_eq!(playlist.tracks[0].position, 1);
        assert_eq!(playlist.tracks[0].title, "Premier titre");
        assert_eq!(playlist.tracks[0].artists, vec!["Artiste A".to_string()]);
        assert_eq!(playlist.tracks[0].duration_ms, Some(183_500));
        assert_eq!(playlist.tracks[0].source_id.as_deref(), Some("abc"));
        assert_eq!(playlist.tracks[1].position, 2);
        assert_eq!(playlist.tracks[1].artists, vec!["Artiste B".to_string()]);
    }

    #[test]
    fn empty_playlist_is_an_error() {
        let json = r#"{"title": "Vide", "entries": []}"#;
        assert!(matches!(
            parse_playlist_json(json, "PL123"),
            Err(Error::EmptyPlaylist)
        ));
    }

    #[test]
    fn invalid_json_is_reported() {
        assert!(parse_playlist_json("pas du json", "PL123").is_err());
    }
}
