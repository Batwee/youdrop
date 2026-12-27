//! Réglages persistants de l'interface.
//!
//! Le fichier est écrit dans le dossier de configuration natif fourni par
//! `directories` : Windows `%APPDATA%\batwee\youdrop\config`, macOS
//! `~/Library/Application Support/io.batwee.youdrop` et Linux `~/.config/youdrop`
//! (ou `$XDG_CONFIG_HOME`). Comme ce sont des réglages d'utilisateur — et non un
//! cache jetable — ils ne sont pas rangés dans le dossier de cache.
//!
//! Lecture et écriture sont « au mieux » : un fichier absent ou illisible fait
//! repartir des valeurs par défaut, et une écriture impossible ne doit jamais
//! interrompre l'application.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::i18n::Lang;
use youdrop::config::OutputFormat;

/// Réglages que l'utilisateur retrouve d'un lancement à l'autre.
///
/// Tous les champs sont optionnels : un champ absent du fichier conserve la
/// valeur par défaut de l'application.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Dossier de sortie retenu.
    pub out_dir: Option<String>,
    /// Format audio retenu.
    pub format: Option<OutputFormat>,
    /// Nombre de pistes traitées simultanément.
    pub concurrency: Option<u32>,
    /// Intégration de la pochette dans les fichiers.
    pub embed_cover: Option<bool>,
    /// Langue choisie ; langue du système au premier lancement.
    pub lang: Option<Lang>,
}

impl Settings {
    /// Charge les réglages enregistrés ; valeurs par défaut si le fichier est
    /// absent, illisible ou invalide.
    pub fn load() -> Self {
        settings_path()
            .and_then(|path| std::fs::read_to_string(path).ok())
            .and_then(|raw| serde_json::from_str(&raw).ok())
            .unwrap_or_default()
    }

    /// Enregistre les réglages (écriture « au mieux », jamais bloquante).
    pub fn save(&self) {
        let Some(path) = settings_path() else {
            return;
        };
        if let Some(parent) = path.parent() {
            if std::fs::create_dir_all(parent).is_err() {
                return;
            }
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(path, json);
        }
    }
}

/// `…/config/settings.json` dans l'emplacement natif de la plateforme.
fn settings_path() -> Option<PathBuf> {
    directories::ProjectDirs::from("io", "batwee", "youdrop")
        .map(|dirs| dirs.config_dir().join("settings.json"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let settings = Settings {
            out_dir: Some("/tmp/out".to_string()),
            format: Some(OutputFormat::Flac),
            concurrency: Some(4),
            embed_cover: Some(false),
            lang: Some(Lang::Es),
        };
        let raw = serde_json::to_string(&settings).expect("sérialisation");
        let parsed: Settings = serde_json::from_str(&raw).expect("désérialisation");
        assert_eq!(parsed.out_dir.as_deref(), Some("/tmp/out"));
        assert_eq!(parsed.format, Some(OutputFormat::Flac));
        assert_eq!(parsed.concurrency, Some(4));
        assert_eq!(parsed.embed_cover, Some(false));
        assert_eq!(parsed.lang, Some(Lang::Es));
    }

    #[test]
    fn missing_fields_keep_defaults() {
        let empty: Settings = serde_json::from_str("{}").expect("objet vide");
        assert!(empty.out_dir.is_none() && empty.format.is_none());
    }
}
