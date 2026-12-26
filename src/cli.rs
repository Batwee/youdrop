//! Interface en ligne de commande.
//!
//! Toutes les chaînes destinées à l'utilisateur sont regroupées ici et dans
//! [`crate::ui`] : le crate `youdrop` ne renvoie que des structures typées
//! ([`youdrop::Error`], [`youdrop::report`]).

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;

use clap::{Parser, ValueEnum};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use youdrop::config::{
    absolutize, FolderLayout, NamingScheme, OutputFormat, PipelineConfig, ProviderConfig,
};
use youdrop::pipeline::{Pipeline, PipelineEvent};
use youdrop::provider::registry_from_config;
use youdrop::report::ReportSummary;
use youdrop::youtube::YouTubeClient;
use youdrop::Error;

/// Message affiché lorsqu'aucune source audio n'est configurée.
pub const NO_PROVIDER_HELP: &str = "\
Aucune source audio n'est configurée.

Renseignez au moins une variable d'environnement :
  • yt-dlp                   installé sur le PATH (ou YOUDROP_YTDLP=<chemin>), ffmpeg requis
  • YOUDROP_LOCAL_INDEX          dossier d'une bibliothèque audio locale à indexer
  • YOUDROP_EXTERNAL_SEARCH_CMD  commande imprimant « titre<TAB>artiste<TAB>durée_ms<TAB>locator »
  • YOUDROP_EXTERNAL_FETCH_CMD   commande récupérant un locator vers {out} (placeholders : {locator}, {out}, {ext})

Le provider yt-dlp est activé par défaut : installez yt-dlp et ffmpeg pour
télécharger l'audio ; définissez YOUDROP_YTDLP= (vide) pour le désactiver.";

/// Récupère les métadonnées d'une playlist YouTube et construit un dossier taggé.
#[derive(Debug, Parser)]
#[command(name = "youdrop", version, about = "Récupère une playlist YouTube depuis son lien et produit un dossier audio taggé.")]
pub struct Cli {
    /// Lien de la playlist YouTube (ou son identifiant). Sans cette option, l'interface graphique s'ouvre.
    #[arg(long, short = 'u', value_name = "URL")]
    pub url: Option<String>,

    /// Dossier racine de sortie (le dossier de la playlist y est créé).
    #[arg(long, short = 'o', value_name = "DIR")]
    pub out: Option<PathBuf>,

    /// Conteneur visé (aucun transcodage : l'extension suit la source).
    #[arg(long, short = 'f', value_enum, value_name = "FORMAT")]
    pub format: Option<FormatArg>,

    /// Nombre de pistes traitées simultanément (1 à 8).
    #[arg(long, short = 'c', value_name = "N")]
    pub concurrency: Option<usize>,

    /// Schéma de nommage des fichiers.
    #[arg(long, value_enum, value_name = "SCHEME")]
    pub naming: Option<NamingArg>,

    /// Rangement en sous-dossiers.
    #[arg(long, value_enum, value_name = "LAYOUT")]
    pub layout: Option<LayoutArg>,

    /// Translittère les noms de fichiers en ASCII.
    #[arg(long)]
    pub ascii: bool,

    /// N'intègre pas la pochette dans les fichiers.
    #[arg(long)]
    pub no_cover: bool,

    /// Écrase les fichiers déjà présents.
    #[arg(long)]
    pub overwrite: bool,
}

/// Conteneur visé, exposé au CLI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum FormatArg {
    Mp3,
    Flac,
    Wav,
    Original,
}

impl From<FormatArg> for OutputFormat {
    fn from(value: FormatArg) -> Self {
        match value {
            FormatArg::Mp3 => OutputFormat::Mp3,
            FormatArg::Flac => OutputFormat::Flac,
            FormatArg::Wav => OutputFormat::Wav,
            FormatArg::Original => OutputFormat::Original,
        }
    }
}

/// Schéma de nommage, exposé au CLI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum NamingArg {
    /// `Artiste - Titre.mp3`
    #[value(name = "artist-title")]
    ArtistTitle,
    /// `01 - Artiste - Titre.mp3`
    #[value(name = "index")]
    Index,
    /// `YYYYMMDD - Artiste - Titre.mp3`
    #[value(name = "date")]
    Date,
}

impl From<NamingArg> for NamingScheme {
    fn from(value: NamingArg) -> Self {
        match value {
            NamingArg::ArtistTitle => NamingScheme::ArtistTitle,
            NamingArg::Index => NamingScheme::IndexArtistTitle,
            NamingArg::Date => NamingScheme::DateArtistTitle,
        }
    }
}

/// Rangement en sous-dossiers, exposé au CLI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum LayoutArg {
    /// Liste plate.
    #[value(name = "flat")]
    Flat,
    /// Un sous-dossier par artiste.
    #[value(name = "artist")]
    Artist,
    /// Un sous-dossier par album.
    #[value(name = "album")]
    Album,
    /// Un sous-dossier `Artiste/Album`.
    #[value(name = "artist-album")]
    ArtistAlbum,
}

impl From<LayoutArg> for FolderLayout {
    fn from(value: LayoutArg) -> Self {
        match value {
            LayoutArg::Flat => FolderLayout::Flat,
            LayoutArg::Artist => FolderLayout::ByArtist,
            LayoutArg::Album => FolderLayout::ByAlbum,
            LayoutArg::ArtistAlbum => FolderLayout::ByArtistAlbum,
        }
    }
}

impl Cli {
    /// Traduit les options en configuration de pipeline (chemins absolus).
    pub fn to_config(&self) -> PipelineConfig {
        let mut config = PipelineConfig {
            out_dir: absolutize(self.out.clone().unwrap_or_else(|| PathBuf::from("out"))),
            ..Default::default()
        };
        if let Some(format) = self.format {
            config.format = format.into();
        }
        if let Some(naming) = self.naming {
            config.naming = naming.into();
        }
        if let Some(layout) = self.layout {
            config.layout = layout.into();
        }
        if let Some(concurrency) = self.concurrency {
            config.concurrency = concurrency;
        }
        if self.ascii {
            config.ascii_filenames = true;
        }
        if self.no_cover {
            config.embed_cover = false;
        }
        if self.overwrite {
            config.overwrite = true;
        }
        config
    }
}

/// Point d'entrée du mode automatisé.
pub fn run(cli: Cli) -> ExitCode {
    let runtime = match tokio::runtime::Builder::new_multi_thread().enable_all().build() {
        Ok(runtime) => runtime,
        Err(error) => {
            eprintln!("Impossible de démarrer le runtime asynchrone : {error}");
            return ExitCode::FAILURE;
        }
    };
    runtime.block_on(run_async(cli))
}

async fn run_async(cli: Cli) -> ExitCode {
    let Some(url) = cli.url.clone().filter(|url| !url.trim().is_empty()) else {
        eprintln!("Aucune source fournie : passez --url, ou lancez l'interface graphique.");
        return ExitCode::from(2);
    };

    let config = cli.to_config();
    if let Err(error) = config.validate() {
        eprintln!("Configuration invalide : {}", describe_error(&error));
        return ExitCode::FAILURE;
    }

    let provider_config = ProviderConfig::from_env();
    let registry = match registry_from_config(&provider_config, config.format).await {
        Ok(registry) => Arc::new(registry),
        Err(error) => {
            eprintln!("Chargement des providers impossible : {}", describe_error(&error));
            return ExitCode::FAILURE;
        }
    };
    if registry.is_empty() {
        eprintln!("{NO_PROVIDER_HELP}");
        return ExitCode::FAILURE;
    }
    println!("Providers actifs : {}", registry.names().join(", "));

    // Métadonnées : la playlist YouTube est résolue depuis son lien via yt-dlp.
    let client = YouTubeClient::from_env();
    let playlist = match client.fetch_playlist(&url).await {
        Ok(playlist) => playlist,
        Err(error) => {
            eprintln!("Récupération de la playlist impossible : {}", describe_error(&error));
            return ExitCode::FAILURE;
        }
    };
    println!("Playlist « {} » : {} piste(s).", playlist.name, playlist.tracks.len());

    let (events_tx, mut events_rx) = mpsc::unbounded_channel();
    let cancel = CancellationToken::new();

    // Ctrl+C : annulation propre (les fichiers temporaires sont nettoyés).
    {
        let cancel = cancel.clone();
        tokio::spawn(async move {
            if tokio::signal::ctrl_c().await.is_ok() {
                eprintln!("\nAnnulation demandée…");
                cancel.cancel();
            }
        });
    }

    let pipeline = match Pipeline::new(config, registry, Some(events_tx), cancel.clone()) {
        Ok(pipeline) => pipeline,
        Err(error) => {
            eprintln!("Initialisation du pipeline impossible : {}", describe_error(&error));
            return ExitCode::FAILURE;
        }
    };

    let printer = tokio::spawn(async move {
        while let Some(event) = events_rx.recv().await {
            print_event(&event);
        }
    });

    let result = pipeline.run(&playlist).await;
    drop(pipeline);
    let _ = printer.await;

    match result {
        Ok(report) => {
            println!();
            print_summary(&report.summary);
            println!("Dossier de sortie : {}", report.output_dir);
            if report.summary.failed > 0 {
                ExitCode::from(1)
            } else {
                ExitCode::SUCCESS
            }
        }
        Err(error) => {
            eprintln!("Échec du traitement : {}", describe_error(&error));
            ExitCode::FAILURE
        }
    }
}

fn print_event(event: &PipelineEvent) {
    match event {
        PipelineEvent::PlaylistResolved { name, total } => {
            println!("Playlist « {name} » : {total} piste(s).");
        }
        PipelineEvent::TrackStarted { position, title } => {
            println!("  [{position}] résolution de « {title} »…");
        }
        PipelineEvent::TrackResolved {
            position,
            provider,
            score,
        } => {
            println!("  [{position}] source retenue : {provider} (score {score:.2}).");
        }
        PipelineEvent::TrackAvailable { position, .. } => {
            println!("  [{position}] fichier téléchargé (écoutable).");
        }
        PipelineEvent::TrackFinished { position, status, .. } => {
            println!("  [{position}] {}.", status_label(*status));
        }
        PipelineEvent::ReportWritten { path } => {
            println!("Rapport écrit : {}", path.display());
        }
    }
}

fn print_summary(summary: &ReportSummary) {
    println!(
        "Terminé : {} réussi(s), {} clip(s) à remplacer, {} échec(s) sur {}.",
        summary.success, summary.clips, summary.failed, summary.total
    );
}

/// Libellé localisé d'un statut de piste.
pub fn status_label(status: youdrop::report::TrackStatus) -> &'static str {
    use youdrop::report::TrackStatus;
    match status {
        TrackStatus::Success => "réussi",
        TrackStatus::Failed => "échec",
    }
}

/// Traduit une erreur du backend en message lisible.
pub fn describe_error(error: &Error) -> String {
    match error {
        Error::InvalidPlaylistReference(reference) => {
            format!("Lien de playlist invalide : {reference}")
        }
        Error::EmptyPlaylist => "La playlist ne contient aucune piste exploitable.".to_string(),
        Error::Http(inner) => format!("Erreur réseau : {inner}"),
        Error::Json(inner) => format!("Réponse illisible : {inner}"),
        Error::Io { path, source } => format!("Erreur d'E/S sur {} : {source}", path.display()),
        Error::Tagging(inner) => format!("Échec d'écriture des tags : {inner}"),
        Error::ProviderUnavailable(provider) => format!("Provider indisponible : {provider}"),
        Error::Provider { provider, detail } => {
            format!("Échec du provider {provider} : {detail}")
        }
        Error::NoSource { position, title } => {
            format!("Aucune source pour la piste {position} « {title} ».")
        }
        Error::ExternalCommand { command, code } => {
            format!("La commande `{command}` a échoué (code {code}). Vérifiez que yt-dlp est installé.")
        }
        Error::InvalidPathComponent(component) => {
            format!("Composant de chemin invalide : {component}")
        }
        Error::Cancelled => "Opération annulée.".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_automation_arguments() {
        let cli = Cli::try_parse_from([
            "youdrop",
            "--url",
            "https://www.youtube.com/playlist?list=PLw-VjHDlEOgvtnnnqWlTqByAtC7tXBg6D",
            "--out",
            "sortie",
            "--format",
            "flac",
            "--concurrency",
            "6",
            "--layout",
            "artist-album",
        ])
        .expect("options valides");

        assert!(cli.url.is_some());
        let config = cli.to_config();
        assert_eq!(config.format, OutputFormat::Flac);
        assert_eq!(config.concurrency, 6);
        assert_eq!(config.layout, FolderLayout::ByArtistAlbum);
        assert!(config.out_dir.is_absolute());
    }

    #[test]
    fn absent_url_selects_the_gui_path() {
        let cli = Cli::try_parse_from(["youdrop"]).expect("aucune option");
        assert!(cli.url.is_none());
    }

    #[test]
    fn defaults_are_applied_when_options_are_missing() {
        let cli = Cli::try_parse_from(["youdrop", "--url", "abc"]).expect("url seule");
        let config = cli.to_config();
        assert_eq!(config.format, OutputFormat::Mp3);
        assert_eq!(config.naming, NamingScheme::ArtistTitle);
        assert_eq!(config.layout, FolderLayout::Flat);
        assert!(config.embed_cover);
    }

    #[test]
    fn unknown_layout_is_rejected() {
        let result = Cli::try_parse_from(["youdrop", "--layout", "bogus"]);
        assert!(result.is_err());
    }
}
