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

use crate::i18n::{
    tr, tr_fmt, CLI_HELP_ASCII, CLI_HELP_CONCURRENCY, CLI_HELP_FORMAT, CLI_HELP_LAYOUT,
    CLI_HELP_NAMING, CLI_HELP_NO_COVER, CLI_HELP_OUT, CLI_HELP_OVERWRITE, CLI_HELP_URL,
};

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
#[command(name = "youdrop", version, about = crate::i18n::tr(crate::i18n::CLI_ABOUT))]
pub struct Cli {
    #[arg(long, short = 'u', value_name = "URL", help = tr(CLI_HELP_URL))]
    pub url: Option<String>,

    #[arg(long, short = 'o', value_name = "DIR", help = tr(CLI_HELP_OUT))]
    pub out: Option<PathBuf>,

    #[arg(long, short = 'f', value_enum, value_name = "FORMAT", help = tr(CLI_HELP_FORMAT))]
    pub format: Option<FormatArg>,

    #[arg(long, short = 'c', value_name = "N", help = tr(CLI_HELP_CONCURRENCY))]
    pub concurrency: Option<usize>,

    #[arg(long, value_enum, value_name = "SCHEME", help = tr(CLI_HELP_NAMING))]
    pub naming: Option<NamingArg>,

    #[arg(long, value_enum, value_name = "LAYOUT", help = tr(CLI_HELP_LAYOUT))]
    pub layout: Option<LayoutArg>,

    #[arg(long, help = tr(CLI_HELP_ASCII))]
    pub ascii: bool,

    #[arg(long, help = tr(CLI_HELP_NO_COVER))]
    pub no_cover: bool,

    #[arg(long, help = tr(CLI_HELP_OVERWRITE))]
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
    #[value(name = "flat", help = tr("Liste plate."))]
    Flat,
    #[value(name = "artist", help = tr("Un sous-dossier par artiste."))]
    Artist,
    #[value(name = "album", help = tr("Un sous-dossier par album."))]
    Album,
    #[value(name = "artist-album", help = tr("Un sous-dossier `Artiste/Album`."))]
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
            eprintln!(
                "{}",
                tr_fmt("Impossible de démarrer le runtime asynchrone : {}", &[&error])
            );
            return ExitCode::FAILURE;
        }
    };
    runtime.block_on(run_async(cli))
}

async fn run_async(cli: Cli) -> ExitCode {
    let Some(url) = cli.url.clone().filter(|url| !url.trim().is_empty()) else {
        eprintln!(
            "{}",
            tr("Aucune source fournie : passez --url, ou lancez l'interface graphique.")
        );
        return ExitCode::from(2);
    };

    let config = cli.to_config();
    if let Err(error) = config.validate() {
        eprintln!(
            "{}",
            tr_fmt("Configuration invalide : {}", &[&describe_error(&error)])
        );
        return ExitCode::FAILURE;
    }

    let provider_config = ProviderConfig::from_env();
    let registry = match registry_from_config(&provider_config, config.format).await {
        Ok(registry) => Arc::new(registry),
        Err(error) => {
            eprintln!(
                "{}",
                tr_fmt("Chargement des providers impossible : {}", &[&describe_error(&error)])
            );
            return ExitCode::FAILURE;
        }
    };
    if registry.is_empty() {
        eprintln!("{}", tr(NO_PROVIDER_HELP));
        return ExitCode::FAILURE;
    }
    println!(
        "{}",
        tr_fmt("Providers actifs : {}", &[&registry.names().join(", ")])
    );

    // Métadonnées : la playlist YouTube est résolue depuis son lien via yt-dlp.
    let client = YouTubeClient::from_env();
    let playlist = match client.fetch_playlist(&url).await {
        Ok(playlist) => playlist,
        Err(error) => {
            eprintln!(
                "{}",
                tr_fmt("Récupération de la playlist impossible : {}", &[&describe_error(&error)])
            );
            return ExitCode::FAILURE;
        }
    };
    println!(
        "{}",
        tr_fmt(
            "Playlist « {} » : {} piste(s).",
            &[&playlist.name, &playlist.tracks.len()]
        )
    );

    let (events_tx, mut events_rx) = mpsc::unbounded_channel();
    let cancel = CancellationToken::new();

    // Ctrl+C : annulation propre (les fichiers temporaires sont nettoyés).
    {
        let cancel = cancel.clone();
        tokio::spawn(async move {
            if tokio::signal::ctrl_c().await.is_ok() {
                eprintln!("\n{}", tr("Annulation demandée…"));
                cancel.cancel();
            }
        });
    }

    let pipeline = match Pipeline::new(config, registry, Some(events_tx), cancel.clone()) {
        Ok(pipeline) => pipeline,
        Err(error) => {
            eprintln!(
                "{}",
                tr_fmt("Initialisation du pipeline impossible : {}", &[&describe_error(&error)])
            );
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
            println!(
                "{}",
                tr_fmt("Dossier de sortie : {}", &[&report.output_dir])
            );
            if report.summary.failed > 0 {
                ExitCode::from(1)
            } else {
                ExitCode::SUCCESS
            }
        }
        Err(error) => {
            eprintln!(
                "{}",
                tr_fmt("Échec du traitement : {}", &[&describe_error(&error)])
            );
            ExitCode::FAILURE
        }
    }
}

fn print_event(event: &PipelineEvent) {
    match event {
        PipelineEvent::PlaylistResolved { name, total } => {
            println!(
                "{}",
                tr_fmt("Playlist « {} » : {} piste(s).", &[name, total])
            );
        }
        PipelineEvent::TrackStarted { position, title } => {
            println!(
                "{}",
                tr_fmt("  [{}] résolution de « {} »…", &[position, title])
            );
        }
        PipelineEvent::TrackResolved {
            position,
            provider,
            score,
        } => {
            let score = format!("{score:.2}");
            println!(
                "{}",
                tr_fmt(
                    "  [{}] source retenue : {} (score {}).",
                    &[position, provider, &score]
                )
            );
        }
        PipelineEvent::TrackAvailable { position, .. } => {
            println!(
                "{}",
                tr_fmt("  [{}] fichier téléchargé (écoutable).", &[position])
            );
        }
        PipelineEvent::TrackFinished { position, status, .. } => {
            println!(
                "{}",
                tr_fmt("  [{}] {}.", &[position, &status_label(*status)])
            );
        }
        PipelineEvent::ReportWritten { path } => {
            println!(
                "{}",
                tr_fmt("Rapport écrit : {}", &[&path.display()])
            );
        }
    }
}

fn print_summary(summary: &ReportSummary) {
    println!(
        "{}",
        tr_fmt(
            "Terminé : {} réussi(s), {} clip(s) à remplacer, {} échec(s) sur {}.",
            &[&summary.success, &summary.clips, &summary.failed, &summary.total]
        )
    );
}

/// Libellé localisé d'un statut de piste.
pub fn status_label(status: youdrop::report::TrackStatus) -> &'static str {
    use youdrop::report::TrackStatus;
    match status {
        TrackStatus::Success => tr("réussi"),
        TrackStatus::Failed => tr("échec"),
    }
}

/// Traduit une erreur du backend en message lisible.
pub fn describe_error(error: &Error) -> String {
    match error {
        Error::InvalidPlaylistReference(reference) => {
            tr_fmt("Lien de playlist invalide : {}", &[reference])
        }
        Error::EmptyPlaylist => tr("La playlist ne contient aucune piste exploitable.").to_string(),
        Error::Http(inner) => tr_fmt("Erreur réseau : {}", &[inner]),
        Error::Json(inner) => tr_fmt("Réponse illisible : {}", &[inner]),
        Error::Io { path, source } => {
            tr_fmt("Erreur d'E/S sur {} : {}", &[&path.display(), &source])
        }
        Error::Tagging(inner) => tr_fmt("Échec d'écriture des tags : {}", &[inner]),
        Error::ProviderUnavailable(provider) => {
            tr_fmt("Provider indisponible : {}", &[provider])
        }
        Error::Provider { provider, detail } => {
            tr_fmt("Échec du provider {} : {}", &[provider, detail])
        }
        Error::NoSource { position, title } => {
            tr_fmt("Aucune source pour la piste {} « {} ».", &[position, title])
        }
        Error::ExternalCommand { command, code } => tr_fmt(
            "La commande `{}` a échoué (code {}). Vérifiez que yt-dlp est installé.",
            &[command, code],
        ),
        Error::InvalidPathComponent(component) => {
            tr_fmt("Composant de chemin invalide : {}", &[component])
        }
        Error::Cancelled => tr("Opération annulée.").to_string(),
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
