//! Localisation de l'interface.
//!
//! Choix de conception : la **chaîne source française sert de clé**. Un appel se
//! lit donc `tr("Paramètres")`, et toute chaîne absente de la table est renvoyée
//! telle quelle — une traduction oubliée dégrade sans jamais casser l'écran.
//!
//! Aucun fichier de traduction externe, aucune analyse à l'exécution : les
//! chaînes sont des littéraux `&'static str` compilés dans le binaire, indexés
//! une seule fois dans une [`HashMap`]. Ajouter une langue = une variante de
//! [`Lang`], une colonne dans [`TABLE`] et rien d'autre.
//!
//! La langue courante est un état global (chargé au démarrage par `main`,
//! modifiable depuis l'onglet Paramètres) : les sites d'appel n'ont donc aucune
//! plomberie à transporter.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use crate::cli::NO_PROVIDER_HELP;

/// Langues prises en charge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    /// Anglais : repli pour toute langue du système non prise en charge.
    En,
    Fr,
    Es,
    De,
    Pt,
    It,
}

impl Lang {
    /// Langues proposées dans le sélecteur, dans l'ordre d'affichage.
    pub const ALL: [Lang; 6] = [Lang::Fr, Lang::En, Lang::Es, Lang::De, Lang::Pt, Lang::It];

    /// Nom de la langue **dans cette langue** : jamais traduit.
    pub fn label(self) -> &'static str {
        match self {
            Lang::En => "English",
            Lang::Fr => "Français",
            Lang::Es => "Español",
            Lang::De => "Deutsch",
            Lang::Pt => "Português",
            Lang::It => "Italiano",
        }
    }

    /// Colonne de [`TABLE`] ; `None` pour le français, qui est la langue source.
    fn column(self) -> Option<usize> {
        match self {
            Lang::Fr => None,
            Lang::En => Some(0),
            Lang::Es => Some(1),
            Lang::De => Some(2),
            Lang::Pt => Some(3),
            Lang::It => Some(4),
        }
    }

    /// Langue correspondant à une locale (`fr`, `fr-FR`, `fr_FR.UTF-8`…).
    ///
    /// Seule la langue compte : la région est ignorée (`pt-BR` → portugais).
    pub fn from_locale(locale: &str) -> Option<Lang> {
        let code: String = locale
            .chars()
            .take_while(char::is_ascii_alphabetic)
            .take(2)
            .collect();
        match code.to_ascii_lowercase().as_str() {
            "en" => Some(Lang::En),
            "fr" => Some(Lang::Fr),
            "es" => Some(Lang::Es),
            "de" => Some(Lang::De),
            "pt" => Some(Lang::Pt),
            "it" => Some(Lang::It),
            _ => None,
        }
    }
}

/// Langue préférée du système, l'anglais par défaut.
///
/// `sys-locale` interroge la source native de chaque plateforme (préférences
/// système Windows, `NSLocale` sur macOS, variables `LC_*`/`LANG` sous Linux) :
/// indispensable pour un `.app` lancé depuis le Finder, où `LANG` est absent.
pub fn os_lang() -> Lang {
    sys_locale::get_locales()
        .find_map(|locale| Lang::from_locale(&locale))
        .unwrap_or(Lang::En)
}

// ---------------------------------------------------------------------------
// Textes de la ligne de commande
// ---------------------------------------------------------------------------

/// Description courte du programme (`--help`).
pub const CLI_ABOUT: &str =
    "Récupère une playlist YouTube depuis son lien et produit un dossier audio taggé.";
pub const CLI_HELP_URL: &str =
    "Lien de la playlist YouTube (ou son identifiant). Sans cette option, l'interface graphique s'ouvre.";
pub const CLI_HELP_OUT: &str = "Dossier racine de sortie (le dossier de la playlist y est créé).";
pub const CLI_HELP_FORMAT: &str =
    "Conteneur visé (aucun transcodage : l'extension suit la source).";
pub const CLI_HELP_CONCURRENCY: &str = "Nombre de pistes traitées simultanément (1 à 8).";
pub const CLI_HELP_NAMING: &str = "Schéma de nommage des fichiers.";
pub const CLI_HELP_LAYOUT: &str = "Rangement en sous-dossiers.";
pub const CLI_HELP_ASCII: &str = "Translittère les noms de fichiers en ASCII.";
pub const CLI_HELP_NO_COVER: &str = "N'intègre pas la pochette dans les fichiers.";
pub const CLI_HELP_OVERWRITE: &str = "Écrase les fichiers déjà présents.";

/// Traductions indexées par la chaîne source française.
///
/// Colonnes : anglais, espagnol, allemand, portugais, italien.
type Entry = (&'static str, [&'static str; 5]);
type Table = &'static [Entry];

/// Table des traductions.
///
/// Les chaînes à trous (`{}`) sont des gabarits destinés à [`tr_fmt`].
static TABLE: Table = &[
    // ----- Barre latérale / réglages -----
    (
        "Paramètres",
        ["Settings", "Ajustes", "Einstellungen", "Configurações", "Impostazioni"],
    ),
    (
        "Langue",
        ["Language", "Idioma", "Sprache", "Idioma", "Lingua"],
    ),
    (
        "Paramètres d'export",
        [
            "Export settings",
            "Ajustes de exportación",
            "Export-Einstellungen",
            "Configurações de exportação",
            "Impostazioni di esportazione",
        ],
    ),
    (
        "Dossier de sortie",
        [
            "Output folder",
            "Carpeta de salida",
            "Ausgabeordner",
            "Pasta de saída",
            "Cartella di output",
        ],
    ),
    ("Changer", ["Change", "Cambiar", "Ändern", "Alterar", "Cambia"]),
    (
        "Format de fichier",
        [
            "File format",
            "Formato de archivo",
            "Dateiformat",
            "Formato do ficheiro",
            "Formato file",
        ],
    ),
    (
        "Variante sans perte (WAV / FLAC)",
        [
            "Lossless variant (WAV / FLAC)",
            "Variante sin pérdidas (WAV / FLAC)",
            "Verlustfreie Variante (WAV / FLAC)",
            "Variante sem perdas (WAV / FLAC)",
            "Variante lossless (WAV / FLAC)",
        ],
    ),
    (
        "Options avancées",
        [
            "Advanced options",
            "Opciones avanzadas",
            "Erweiterte Optionen",
            "Opções avançadas",
            "Opzioni avanzate",
        ],
    ),
    ("Workers", ["Workers", "Workers", "Worker", "Workers", "Worker"]),
    (
        "Pochette intégrée",
        [
            "Embed cover art",
            "Incrustar portada",
            "Cover einbetten",
            "Incorporar capa",
            "Incorpora copertina",
        ],
    ),
    (
        "Artiste - Titre.{}",
        [
            "Artist - Title.{}",
            "Artista - Título.{}",
            "Künstler - Titel.{}",
            "Artista - Título.{}",
            "Artista - Titolo.{}",
        ],
    ),
    // ----- Zone principale -----
    (
        "Lien de la playlist YouTube",
        [
            "YouTube playlist link",
            "Enlace de la lista de YouTube",
            "YouTube-Playlist-Link",
            "Ligação da playlist do YouTube",
            "Link della playlist YouTube",
        ],
    ),
    (
        "Ouvrir YouTube",
        ["Open YouTube", "Abrir YouTube", "YouTube öffnen", "Abrir YouTube", "Apri YouTube"],
    ),
    (
        "Charger une playlist démo",
        [
            "Load a demo playlist",
            "Cargar una lista de demostración",
            "Demo-Playlist laden",
            "Carregar uma playlist de demonstração",
            "Carica una playlist demo",
        ],
    ),
    (
        "Collez le lien d'une playlist YouTube ci-dessus",
        [
            "Paste a YouTube playlist link above",
            "Pega arriba el enlace de una lista de YouTube",
            "Fügen Sie oben einen YouTube-Playlist-Link ein",
            "Cole acima a ligação de uma playlist do YouTube",
            "Incolla sopra il link di una playlist YouTube",
        ],
    ),
    (
        "Ex. https://www.youtube.com/playlist?list=… — les titres, durées et miniatures sont récupérés automatiquement via yt-dlp",
        [
            "E.g. https://www.youtube.com/playlist?list=… — titles, durations and thumbnails are fetched automatically via yt-dlp",
            "Ej. https://www.youtube.com/playlist?list=… — los títulos, duraciones y miniaturas se obtienen automáticamente mediante yt-dlp",
            "Bsp. https://www.youtube.com/playlist?list=… — Titel, Laufzeiten und Vorschaubilder werden automatisch über yt-dlp abgerufen",
            "Ex. https://www.youtube.com/playlist?list=… — títulos, durações e miniaturas são obtidos automaticamente via yt-dlp",
            "Es. https://www.youtube.com/playlist?list=… — titoli, durate e miniature vengono recuperati automaticamente tramite yt-dlp",
        ],
    ),
    // ----- Messages / toasts -----
    (
        "Sélectionnez au moins un titre à convertir.",
        [
            "Select at least one track to convert.",
            "Selecciona al menos un título para convertir.",
            "Wählen Sie mindestens einen Titel zum Konvertieren aus.",
            "Selecione pelo menos um título para converter.",
            "Seleziona almeno un brano da convertire.",
        ],
    ),
    (
        "Collez le lien d'une playlist YouTube pour commencer.",
        [
            "Paste a YouTube playlist link to get started.",
            "Pega el enlace de una lista de YouTube para empezar.",
            "Fügen Sie einen YouTube-Playlist-Link ein, um zu starten.",
            "Cole a ligação de uma playlist do YouTube para começar.",
            "Incolla il link di una playlist YouTube per iniziare.",
        ],
    ),
    (
        "Piste remplacée, mais la source reste un clip.",
        [
            "Track replaced, but the source is still a clip.",
            "Pista sustituida, pero la fuente sigue siendo un clip.",
            "Titel ersetzt, aber die Quelle ist weiterhin ein Clip.",
            "Título substituído, mas a fonte continua a ser um clipe.",
            "Brano sostituito, ma la fonte è ancora un clip.",
        ],
    ),
    (
        "Piste remplacée.",
        [
            "Track replaced.",
            "Pista sustituida.",
            "Titel ersetzt.",
            "Título substituído.",
            "Brano sostituito.",
        ],
    ),
    (
        "Le remplacement a échoué.",
        [
            "The replacement failed.",
            "La sustitución ha fallado.",
            "Das Ersetzen ist fehlgeschlagen.",
            "A substituição falhou.",
            "La sostituzione non è riuscita.",
        ],
    ),
    (
        "Terminé : {} réussi(s), {} clip(s) à remplacer, {} échec(s).",
        [
            "Done: {} succeeded, {} clip(s) to replace, {} failed.",
            "Completado: {} correctos, {} clip(s) por sustituir, {} fallidos.",
            "Fertig: {} erfolgreich, {} Clip(s) zu ersetzen, {} fehlgeschlagen.",
            "Concluído: {} com êxito, {} clipe(s) a substituir, {} falhados.",
            "Completato: {} riusciti, {} clip da sostituire, {} non riusciti.",
        ],
    ),
    (
        "Arrêt demandé : les pistes en cours se terminent.",
        [
            "Stop requested: tracks in progress will finish.",
            "Detención solicitada: las pistas en curso finalizarán.",
            "Stopp angefordert: laufende Titel werden abgeschlossen.",
            "Paragem solicitada: os títulos em curso vão terminar.",
            "Interruzione richiesta: i brani in corso verranno completati.",
        ],
    ),
    (
        "Impossible de démarrer le runtime asynchrone : {}",
        [
            "Failed to start the async runtime: {}",
            "No se pudo iniciar el runtime asíncrono: {}",
            "Asynchrone Laufzeit konnte nicht gestartet werden: {}",
            "Não foi possível iniciar o runtime assíncrono: {}",
            "Impossibile avviare il runtime asincrono: {}",
        ],
    ),
    (
        "Erreur d'interface : {}",
        [
            "Interface error: {}",
            "Error de interfaz: {}",
            "Schnittstellenfehler: {}",
            "Erro de interface: {}",
            "Errore dell'interfaccia: {}",
        ],
    ),
    // ----- Carte playlist / progression -----
    (
        "{} / {} titres sélectionnés  •  {}  •  {}",
        [
            "{} / {} tracks selected  •  {}  •  {}",
            "{} / {} pistas seleccionadas  •  {}  •  {}",
            "{} / {} Titel ausgewählt  •  {}  •  {}",
            "{} / {} títulos selecionados  •  {}  •  {}",
            "{} / {} brani selezionati  •  {}  •  {}",
        ],
    ),
    (
        "{} réussi(s)  •  {} clip(s)  •  {} échec(s)",
        [
            "{} succeeded  •  {} clip(s)  •  {} failed",
            "{} correctos  •  {} clip(s)  •  {} fallidos",
            "{} erfolgreich  •  {} Clip(s)  •  {} fehlgeschlagen",
            "{} com êxito  •  {} clipe(s)  •  {} falhados",
            "{} riusciti  •  {} clip  •  {} non riusciti",
        ],
    ),
    (
        "Charger une autre",
        ["Load another", "Cargar otra", "Andere laden", "Carregar outra", "Carica un'altra"],
    ),
    (
        "Export terminé",
        [
            "Export finished",
            "Exportación completada",
            "Export abgeschlossen",
            "Exportação concluída",
            "Esportazione completata",
        ],
    ),
    ("Prêt", ["Ready", "Listo", "Bereit", "Pronto", "Pronto"]),
    (
        "{} / {} terminés ({}%)",
        [
            "{} / {} done ({}%)",
            "{} / {} completados ({}%)",
            "{} / {} abgeschlossen ({}%)",
            "{} / {} concluídos ({}%)",
            "{} / {} completati ({}%)",
        ],
    ),
    // ----- Barre d'actions -----
    (
        "Téléchargement en cours…",
        [
            "Download in progress…",
            "Descarga en curso…",
            "Download läuft…",
            "Transferência em curso…",
            "Download in corso…",
        ],
    ),
    (
        "Prêt — Aucun téléchargement en cours",
        [
            "Ready — No download in progress",
            "Listo — Ninguna descarga en curso",
            "Bereit — Kein Download aktiv",
            "Pronto — Nenhuma transferência em curso",
            "Pronto — Nessun download in corso",
        ],
    ),
    (
        "Arrêter le téléchargement",
        [
            "Stop the download",
            "Detener la descarga",
            "Download stoppen",
            "Parar a transferência",
            "Interrompi il download",
        ],
    ),
    (
        "Lancer le téléchargement",
        [
            "Start the download",
            "Iniciar la descarga",
            "Download starten",
            "Iniciar a transferência",
            "Avvia il download",
        ],
    ),
    (
        "Ouvrir le dossier",
        ["Open folder", "Abrir carpeta", "Ordner öffnen", "Abrir pasta", "Apri cartella"],
    ),
    // ----- Confirmation d'arrêt -----
    (
        "Êtes-vous sûr de vouloir arrêter le téléchargement ?",
        [
            "Are you sure you want to stop the download?",
            "¿Seguro que quieres detener la descarga?",
            "Möchten Sie den Download wirklich stoppen?",
            "Tem a certeza de que quer parar a transferência?",
            "Vuoi davvero interrompere il download?",
        ],
    ),
    (
        "Les pistes déjà terminées sont conservées.",
        [
            "Already finished tracks are kept.",
            "Las pistas ya terminadas se conservan.",
            "Bereits abgeschlossene Titel bleiben erhalten.",
            "Os títulos já concluídos são mantidos.",
            "I brani già completati vengono conservati.",
        ],
    ),
    (
        "Oui, arrêter",
        ["Yes, stop", "Sí, detener", "Ja, stoppen", "Sim, parar", "Sì, interrompi"],
    ),
    ("Annuler", ["Cancel", "Cancelar", "Abbrechen", "Cancelar", "Annulla"]),
    // ----- Tableau des pistes -----
    ("SOURCE", ["SOURCE", "FUENTE", "QUELLE", "FONTE", "FONTE"]),
    (
        "TITRE / ARTISTE",
        [
            "TITLE / ARTIST",
            "TÍTULO / ARTISTA",
            "TITEL / KÜNSTLER",
            "TÍTULO / ARTISTA",
            "TITOLO / ARTISTA",
        ],
    ),
    ("ALBUM", ["ALBUM", "ÁLBUM", "ALBUM", "ÁLBUM", "ALBUM"]),
    (
        "DURÉE",
        ["DURATION", "DURACIÓN", "DAUER", "DURAÇÃO", "DURATA"],
    ),
    ("STATUT", ["STATUS", "ESTADO", "STATUS", "ESTADO", "STATO"]),
    ("FICHIER", ["FILE", "ARCHIVO", "DATEI", "FICHEIRO", "FILE"]),
    ("Ouvrir la vidéo source", [
        "Open source video",
        "Abrir el vídeo de origen",
        "Quellvideo öffnen",
        "Abrir o vídeo de origem",
        "Apri il video di origine",
    ]),
    // ----- Statuts de piste -----
    ("En attente", ["Waiting", "En espera", "Wartet", "Aguardando", "In attesa"]),
    (
        "Recherche yt-dlp",
        ["Searching yt-dlp", "Buscando yt-dlp", "yt-dlp-Suche", "A pesquisar yt-dlp", "Ricerca yt-dlp"],
    ),
    (
        "Téléchargement",
        ["Downloading", "Descargando", "Wird geladen", "A transferir", "Scaricamento"],
    ),
    ("✔ Terminé", ["✔ Done", "✔ Completado", "✔ Fertig", "✔ Concluído", "✔ Completato"]),
    ("Clip", ["Clip", "Clip", "Clip", "Clipe", "Clip"]),
    (
        "Échec",
        ["Failed", "Error", "Fehlgeschlagen", "Falhou", "Non riuscito"],
    ),
    // ----- Actions de ligne -----
    ("Remplacement…", [
        "Replacing…",
        "Sustituyendo…",
        "Wird ersetzt…",
        "A substituir…",
        "Sostituzione…",
    ]),
    ("▶ Écouter", ["▶ Listen", "▶ Escuchar", "▶ Anhören", "▶ Ouvir", "▶ Ascolta"]),
    (
        "↻ Remplacer (audio)",
        [
            "↻ Replace (audio)",
            "↻ Sustituir (audio)",
            "↻ Ersetzen (Audio)",
            "↻ Substituir (áudio)",
            "↻ Sostituisci (audio)",
        ],
    ),
    (
        "↻ Remplacer",
        ["↻ Replace", "↻ Sustituir", "↻ Ersetzen", "↻ Substituir", "↻ Sostituisci"],
    ),
    (
        "↻ Réessayer",
        ["↻ Retry", "↻ Reintentar", "↻ Erneut versuchen", "↻ Tentar novamente", "↻ Riprova"],
    ),
    // ----- Messages de la ligne de commande -----
    (NO_PROVIDER_HELP, [
        "No audio source is configured.\n\nSet at least one environment variable:\n  • yt-dlp                   installed on the PATH (or YOUDROP_YTDLP=<path>), ffmpeg required\n  • YOUDROP_LOCAL_INDEX          folder of a local audio library to index\n  • YOUDROP_EXTERNAL_SEARCH_CMD  command printing “title<TAB>artist<TAB>duration_ms<TAB>locator”\n  • YOUDROP_EXTERNAL_FETCH_CMD   command fetching a locator to {out} (placeholders: {locator}, {out}, {ext})\n\nThe yt-dlp provider is enabled by default: install yt-dlp and ffmpeg to\ndownload the audio; set YOUDROP_YTDLP= (empty) to disable it.",
        "No hay ninguna fuente de audio configurada.\n\nDefine al menos una variable de entorno:\n  • yt-dlp                   instalado en el PATH (o YOUDROP_YTDLP=<ruta>), se requiere ffmpeg\n  • YOUDROP_LOCAL_INDEX          carpeta de una biblioteca de audio local que indexar\n  • YOUDROP_EXTERNAL_SEARCH_CMD  comando que imprime «título<TAB>artista<TAB>duración_ms<TAB>locator»\n  • YOUDROP_EXTERNAL_FETCH_CMD   comando que obtiene un locator hacia {out} (marcadores: {locator}, {out}, {ext})\n\nEl proveedor yt-dlp está activado por defecto: instala yt-dlp y ffmpeg para\ndescargar el audio; define YOUDROP_YTDLP= (vacío) para desactivarlo.",
        "Es ist keine Audioquelle konfiguriert.\n\nLegen Sie mindestens eine Umgebungsvariable fest:\n  • yt-dlp                   im PATH installiert (oder YOUDROP_YTDLP=<Pfad>), ffmpeg erforderlich\n  • YOUDROP_LOCAL_INDEX          Ordner einer zu indexierenden lokalen Audiobibliothek\n  • YOUDROP_EXTERNAL_SEARCH_CMD  Befehl, der „Titel<TAB>Künstler<TAB>Dauer_ms<TAB>locator“ ausgibt\n  • YOUDROP_EXTERNAL_FETCH_CMD   Befehl, der einen locator nach {out} holt (Platzhalter: {locator}, {out}, {ext})\n\nDer yt-dlp-Provider ist standardmäßig aktiviert: installieren Sie yt-dlp und\nffmpeg, um das Audio herunterzuladen; setzen Sie YOUDROP_YTDLP= (leer) zum Deaktivieren.",
        "Não está configurada nenhuma fonte de áudio.\n\nDefina pelo menos uma variável de ambiente:\n  • yt-dlp                   instalado no PATH (ou YOUDROP_YTDLP=<caminho>), ffmpeg necessário\n  • YOUDROP_LOCAL_INDEX          pasta de uma biblioteca de áudio local a indexar\n  • YOUDROP_EXTERNAL_SEARCH_CMD  comando que imprime «título<TAB>artista<TAB>duração_ms<TAB>locator»\n  • YOUDROP_EXTERNAL_FETCH_CMD   comando que obtém um locator para {out} (marcadores: {locator}, {out}, {ext})\n\nO fornecedor yt-dlp está ativado por predefinição: instale yt-dlp e ffmpeg para\ntransferir o áudio; defina YOUDROP_YTDLP= (vazio) para o desativar.",
        "Non è configurata alcuna sorgente audio.\n\nImposta almeno una variabile d'ambiente:\n  • yt-dlp                   installato nel PATH (o YOUDROP_YTDLP=<percorso>), ffmpeg richiesto\n  • YOUDROP_LOCAL_INDEX          cartella di una libreria audio locale da indicizzare\n  • YOUDROP_EXTERNAL_SEARCH_CMD  comando che stampa «titolo<TAB>artista<TAB>durata_ms<TAB>locator»\n  • YOUDROP_EXTERNAL_FETCH_CMD   comando che recupera un locator verso {out} (segnaposto: {locator}, {out}, {ext})\n\nIl provider yt-dlp è attivo per impostazione predefinita: installa yt-dlp e\nffmpeg per scaricare l'audio; imposta YOUDROP_YTDLP= (vuoto) per disattivarlo.",
    ]),
    (CLI_ABOUT, [
        "Fetches a YouTube playlist from its link and builds a tagged audio folder.",
        "Obtiene una lista de YouTube a partir de su enlace y crea una carpeta de audio etiquetada.",
        "Ruft eine YouTube-Playlist über ihren Link ab und erstellt einen getaggten Audio-Ordner.",
        "Obtém uma playlist do YouTube a partir da respetiva ligação e cria uma pasta de áudio etiquetada.",
        "Recupera una playlist YouTube dal suo link e crea una cartella audio con tag.",
    ]),
    (CLI_HELP_URL, [
        "YouTube playlist link (or its ID). Without this option, the graphical interface opens.",
        "Enlace de la lista de YouTube (o su identificador). Sin esta opción, se abre la interfaz gráfica.",
        "YouTube-Playlist-Link (oder deren ID). Ohne diese Option öffnet sich die grafische Oberfläche.",
        "Ligação da playlist do YouTube (ou o respetivo ID). Sem esta opção, abre-se a interface gráfica.",
        "Link della playlist YouTube (o il suo ID). Senza questa opzione si apre l'interfaccia grafica.",
    ]),
    (CLI_HELP_OUT, [
        "Output root folder (the playlist folder is created inside it).",
        "Carpeta raíz de salida (la carpeta de la lista se crea dentro).",
        "Ausgabe-Stammordner (der Playlist-Ordner wird darin erstellt).",
        "Pasta raiz de saída (a pasta da playlist é criada dentro).",
        "Cartella radice di output (la cartella della playlist viene creata al suo interno).",
    ]),
    (CLI_HELP_FORMAT, [
        "Target container (no transcoding: the extension follows the source).",
        "Contenedor de destino (sin transcodificación: la extensión sigue a la fuente).",
        "Zielcontainer (keine Transkodierung: die Erweiterung folgt der Quelle).",
        "Contentor de destino (sem transcodificação: a extensão segue a fonte).",
        "Contenitore di destinazione (nessuna transcodifica: l'estensione segue la fonte).",
    ]),
    (CLI_HELP_CONCURRENCY, [
        "Number of tracks processed simultaneously (1 to 8).",
        "Número de pistas procesadas simultáneamente (1 a 8).",
        "Anzahl gleichzeitig verarbeiteter Titel (1 bis 8).",
        "Número de títulos processados simultaneamente (1 a 8).",
        "Numero di brani elaborati contemporaneamente (da 1 a 8).",
    ]),
    (CLI_HELP_NAMING, [
        "File naming scheme.",
        "Esquema de nombres de archivo.",
        "Dateinamensschema.",
        "Esquema de nomes de ficheiros.",
        "Schema di denominazione dei file.",
    ]),
    (CLI_HELP_LAYOUT, [
        "Subfolder arrangement.",
        "Organización en subcarpetas.",
        "Anordnung in Unterordnern.",
        "Organização em subpastas.",
        "Organizzazione in sottocartelle.",
    ]),
    (CLI_HELP_ASCII, [
        "Transliterates file names to ASCII.",
        "Translitera los nombres de archivo a ASCII.",
        "Transkribiert Dateinamen in ASCII.",
        "Translitera os nomes de ficheiros para ASCII.",
        "Traslittera i nomi dei file in ASCII.",
    ]),
    (CLI_HELP_NO_COVER, [
        "Does not embed the cover art in the files.",
        "No incrusta la portada en los archivos.",
        "Bettet das Cover nicht in die Dateien ein.",
        "Não incorpora a capa nos ficheiros.",
        "Non incorpora la copertina nei file.",
    ]),
    (CLI_HELP_OVERWRITE, [
        "Overwrites existing files.",
        "Sobrescribe los archivos existentes.",
        "Überschreibt vorhandene Dateien.",
        "Substitui os ficheiros existentes.",
        "Sovrascrive i file esistenti.",
    ]),
    (
        "Aucune source fournie : passez --url, ou lancez l'interface graphique.",
        [
            "No source provided: pass --url, or launch the graphical interface.",
            "No se proporcionó ninguna fuente: usa --url o abre la interfaz gráfica.",
            "Keine Quelle angegeben: übergeben Sie --url oder starten Sie die grafische Oberfläche.",
            "Nenhuma fonte fornecida: use --url ou abra a interface gráfica.",
            "Nessuna fonte fornita: usa --url oppure avvia l'interfaccia grafica.",
        ],
    ),
    (
        "Liste plate.",
        ["Flat list.", "Lista plana.", "Flache Liste.", "Lista plana.", "Elenco piatto."],
    ),
    (
        "Un sous-dossier par artiste.",
        [
            "One subfolder per artist.",
            "Una subcarpeta por artista.",
            "Ein Unterordner pro Künstler.",
            "Uma subpasta por artista.",
            "Una sottocartella per artista.",
        ],
    ),
    (
        "Un sous-dossier par album.",
        [
            "One subfolder per album.",
            "Una subcarpeta por álbum.",
            "Ein Unterordner pro Album.",
            "Uma subpasta por álbum.",
            "Una sottocartella per album.",
        ],
    ),
    (
        "Un sous-dossier `Artiste/Album`.",
        [
            "One subfolder `Artist/Album`.",
            "Una subcarpeta `Artista/Álbum`.",
            "Ein Unterordner `Künstler/Album`.",
            "Uma subpasta `Artista/Álbum`.",
            "Una sottocartella `Artista/Album`.",
        ],
    ),
    (
        "Configuration invalide : {}",
        [
            "Invalid configuration: {}",
            "Configuración no válida: {}",
            "Ungültige Konfiguration: {}",
            "Configuração inválida: {}",
            "Configurazione non valida: {}",
        ],
    ),
    (
        "Chargement des providers impossible : {}",
        [
            "Failed to load providers: {}",
            "No se pudieron cargar los proveedores: {}",
            "Provider konnten nicht geladen werden: {}",
            "Não foi possível carregar os fornecedores: {}",
            "Impossibile caricare i provider: {}",
        ],
    ),
    (
        "Providers actifs : {}",
        [
            "Active providers: {}",
            "Proveedores activos: {}",
            "Aktive Provider: {}",
            "Fornecedores ativos: {}",
            "Provider attivi: {}",
        ],
    ),
    (
        "Récupération de la playlist impossible : {}",
        [
            "Failed to fetch the playlist: {}",
            "No se pudo obtener la lista: {}",
            "Playlist konnte nicht abgerufen werden: {}",
            "Não foi possível obter a playlist: {}",
            "Impossibile recuperare la playlist: {}",
        ],
    ),
    (
        "Playlist « {} » : {} piste(s).",
        [
            "Playlist \"{}\": {} track(s).",
            "Lista «{}»: {} pista(s).",
            "Playlist „{}“: {} Titel.",
            "Playlist «{}»: {} título(s).",
            "Playlist «{}»: {} brani.",
        ],
    ),
    (
        "Annulation demandée…",
        [
            "Cancellation requested…",
            "Cancelación solicitada…",
            "Abbruch angefordert…",
            "Cancelamento solicitado…",
            "Annullamento richiesto…",
        ],
    ),
    (
        "Initialisation du pipeline impossible : {}",
        [
            "Failed to initialize the pipeline: {}",
            "No se pudo inicializar el pipeline: {}",
            "Pipeline konnte nicht initialisiert werden: {}",
            "Não foi possível inicializar o pipeline: {}",
            "Impossibile inizializzare la pipeline: {}",
        ],
    ),
    (
        "Dossier de sortie : {}",
        [
            "Output folder: {}",
            "Carpeta de salida: {}",
            "Ausgabeordner: {}",
            "Pasta de saída: {}",
            "Cartella di output: {}",
        ],
    ),
    (
        "Échec du traitement : {}",
        [
            "Processing failed: {}",
            "El procesamiento ha fallado: {}",
            "Verarbeitung fehlgeschlagen: {}",
            "O processamento falhou: {}",
            "Elaborazione non riuscita: {}",
        ],
    ),
    (
        "  [{}] résolution de « {} »…",
        [
            "  [{}] resolving \"{}\"…",
            "  [{}] resolviendo «{}»…",
            "  [{}] Auflösen von „{}“…",
            "  [{}] a resolver «{}»…",
            "  [{}] risoluzione di «{}»…",
        ],
    ),
    (
        "  [{}] source retenue : {} (score {}).",
        [
            "  [{}] source selected: {} (score {}).",
            "  [{}] fuente elegida: {} (puntuación {}).",
            "  [{}] gewählte Quelle: {} (Score {}).",
            "  [{}] fonte escolhida: {} (pontuação {}).",
            "  [{}] fonte scelta: {} (punteggio {}).",
        ],
    ),
    (
        "  [{}] fichier téléchargé (écoutable).",
        [
            "  [{}] file downloaded (playable).",
            "  [{}] archivo descargado (reproducible).",
            "  [{}] Datei heruntergeladen (abspielbar).",
            "  [{}] ficheiro transferido (reproduzível).",
            "  [{}] file scaricato (riproducibile).",
        ],
    ),
    ("  [{}] {}.", ["  [{}] {}.", "  [{}] {}.", "  [{}] {}.", "  [{}] {}.", "  [{}] {}."]),
    (
        "Rapport écrit : {}",
        [
            "Report written: {}",
            "Informe escrito: {}",
            "Bericht geschrieben: {}",
            "Relatório escrito: {}",
            "Report scritto: {}",
        ],
    ),
    (
        "Terminé : {} réussi(s), {} clip(s) à remplacer, {} échec(s) sur {}.",
        [
            "Done: {} succeeded, {} clip(s) to replace, {} failed out of {}.",
            "Completado: {} correctos, {} clip(s) por sustituir, {} fallidos de {}.",
            "Fertig: {} erfolgreich, {} Clip(s) zu ersetzen, {} von {} fehlgeschlagen.",
            "Concluído: {} com êxito, {} clipe(s) a substituir, {} falhados de {}.",
            "Completato: {} riusciti, {} clip da sostituire, {} non riusciti su {}.",
        ],
    ),
    ("réussi", ["succeeded", "correcto", "erfolgreich", "com êxito", "riuscito"]),
    ("échec", ["failed", "fallido", "fehlgeschlagen", "falhado", "non riuscito"]),
    // ----- Messages d'erreur (describe_error) -----
    (
        "Lien de playlist invalide : {}",
        [
            "Invalid playlist link: {}",
            "Enlace de lista no válido: {}",
            "Ungültiger Playlist-Link: {}",
            "Ligação de playlist inválida: {}",
            "Link della playlist non valido: {}",
        ],
    ),
    (
        "La playlist ne contient aucune piste exploitable.",
        [
            "The playlist contains no usable track.",
            "La lista no contiene ninguna pista utilizable.",
            "Die Playlist enthält keinen nutzbaren Titel.",
            "A playlist não contém nenhum título utilizável.",
            "La playlist non contiene alcun brano utilizzabile.",
        ],
    ),
    (
        "Erreur réseau : {}",
        ["Network error: {}", "Error de red: {}", "Netzwerkfehler: {}", "Erro de rede: {}", "Errore di rete: {}"],
    ),
    (
        "Réponse illisible : {}",
        [
            "Unreadable response: {}",
            "Respuesta ilegible: {}",
            "Unlesbare Antwort: {}",
            "Resposta ilegível: {}",
            "Risposta illeggibile: {}",
        ],
    ),
    (
        "Erreur d'E/S sur {} : {}",
        [
            "I/O error on {}: {}",
            "Error de E/S en {}: {}",
            "E/A-Fehler bei {}: {}",
            "Erro de E/S em {}: {}",
            "Errore di I/O su {}: {}",
        ],
    ),
    (
        "Échec d'écriture des tags : {}",
        [
            "Failed to write tags: {}",
            "No se pudieron escribir las etiquetas: {}",
            "Schreiben der Tags fehlgeschlagen: {}",
            "Falha ao escrever as etiquetas: {}",
            "Scrittura dei tag non riuscita: {}",
        ],
    ),
    (
        "Provider indisponible : {}",
        [
            "Provider unavailable: {}",
            "Proveedor no disponible: {}",
            "Provider nicht verfügbar: {}",
            "Fornecedor indisponível: {}",
            "Provider non disponibile: {}",
        ],
    ),
    (
        "Échec du provider {} : {}",
        [
            "Provider {} failed: {}",
            "El proveedor {} ha fallado: {}",
            "Provider {} fehlgeschlagen: {}",
            "O fornecedor {} falhou: {}",
            "Il provider {} non è riuscito: {}",
        ],
    ),
    (
        "Aucune source pour la piste {} « {} ».",
        [
            "No source for track {} \"{}\".",
            "Ninguna fuente para la pista {} «{}».",
            "Keine Quelle für Titel {} „{}“.",
            "Nenhuma fonte para o título {} «{}».",
            "Nessuna fonte per il brano {} «{}».",
        ],
    ),
    (
        "La commande `{}` a échoué (code {}). Vérifiez que yt-dlp est installé.",
        [
            "The command `{}` failed (code {}). Check that yt-dlp is installed.",
            "El comando `{}` ha fallado (código {}). Comprueba que yt-dlp esté instalado.",
            "Der Befehl `{}` ist fehlgeschlagen (Code {}). Prüfen Sie, ob yt-dlp installiert ist.",
            "O comando `{}` falhou (código {}). Verifique se o yt-dlp está instalado.",
            "Il comando `{}` non è riuscito (codice {}). Verifica che yt-dlp sia installato.",
        ],
    ),
    (
        "Composant de chemin invalide : {}",
        [
            "Invalid path component: {}",
            "Componente de ruta no válido: {}",
            "Ungültige Pfadkomponente: {}",
            "Componente de caminho inválido: {}",
            "Componente di percorso non valido: {}",
        ],
    ),
    (
        "Opération annulée.",
        [
            "Operation cancelled.",
            "Operación cancelada.",
            "Vorgang abgebrochen.",
            "Operação cancelada.",
            "Operazione annullata.",
        ],
    ),
];

/// Index construit au premier appel (une seule allocation pour tout le binaire).
static INDEX: OnceLock<HashMap<&'static str, [&'static str; 5]>> = OnceLock::new();

/// Langue courante, stockée sous forme d'index dans [`Lang::ALL`].
///
/// La valeur initiale est le français : la langue source sert de repli tant que
/// `main` n'a pas appelé [`set_lang`].
static CURRENT: AtomicU8 = AtomicU8::new(0);

/// Change la langue de l'interface ; effet immédiat (au prochain rendu).
pub fn set_lang(lang: Lang) {
    let index = Lang::ALL.iter().position(|candidate| *candidate == lang);
    CURRENT.store(index.unwrap_or(0) as u8, Ordering::Relaxed);
}

/// Langue courante de l'interface.
pub fn current_lang() -> Lang {
    Lang::ALL
        .get(CURRENT.load(Ordering::Relaxed) as usize)
        .copied()
        .unwrap_or(Lang::Fr)
}

/// Traduit une chaîne source française dans la langue courante.
///
/// Une chaîne absente de [`TABLE`] est renvoyée telle quelle.
pub fn tr(source: &'static str) -> &'static str {
    let Some(column) = current_lang().column() else {
        return source;
    };
    index()
        .get(source)
        .map_or(source, |entry| entry[column])
}

/// Traduit un gabarit (`{}`) puis interpole les arguments dans l'ordre.
///
/// Même principe que `format!`, mais le gabarit peut être traduit à
/// l'exécution : `format!` exige un littéral, ce que [`tr`] n'est pas.
pub fn tr_fmt(template: &'static str, args: &[&dyn std::fmt::Display]) -> String {
    use std::fmt::Write;

    let translated = tr(template);
    let mut out = String::with_capacity(translated.len() + 8 * args.len());
    let mut parts = translated.split("{}");
    if let Some(head) = parts.next() {
        out.push_str(head);
    }
    for arg in args {
        match parts.next() {
            Some(tail) => {
                let _ = write!(out, "{arg}{tail}");
            }
            None => break,
        }
    }
    out
}

fn index() -> &'static HashMap<&'static str, [&'static str; 5]> {
    INDEX.get_or_init(|| TABLE.iter().copied().collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locale_codes_map_to_languages() {
        assert_eq!(Lang::from_locale("fr-FR"), Some(Lang::Fr));
        assert_eq!(Lang::from_locale("pt_BR.UTF-8"), Some(Lang::Pt));
        assert_eq!(Lang::from_locale("xx"), None);
    }

    #[test]
    fn table_sources_are_unique() {
        let mut seen = std::collections::HashSet::new();
        for (source, _) in TABLE {
            assert!(seen.insert(*source), "source dupliquée dans TABLE : {source}");
        }
    }

    #[test]
    fn any_language_returns_a_human_label() {
        for lang in Lang::ALL {
            assert!(!lang.label().is_empty());
        }
    }

    #[test]
    fn template_placeholders_are_preserved_in_every_language() {
        // Un gabarit doit conserver autant de `{}` dans chaque colonne que dans
        // la source : sinon `tr_fmt` perdrait un argument.
        for (source, columns) in TABLE {
            let expected = source.matches("{}").count();
            for column in columns {
                assert_eq!(
                    column.matches("{}").count(),
                    expected,
                    "gabarit incohérent pour « {source} » : {column}"
                );
            }
        }
    }

    #[test]
    fn tr_fmt_interpolates_in_order() {
        set_lang(Lang::Fr);
        assert_eq!(tr_fmt("{} / {} terminés", &[&3, &5]), "3 / 5 terminés");
    }
}
