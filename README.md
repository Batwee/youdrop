# YouDrop

**Windows:** [**download the latest YouDrop.exe**](https://github.com/Batwee/youdrop/releases/latest/download/YouDrop.exe) — one click, no build required.

YouDrop is a small desktop app (Rust, single binary). Give it a **YouTube playlist
link** and it builds a clean audio folder: normalized file names, ID3v2 / Vorbis
tags, embedded cover art and a JSON run report.

It also flags **clips** (music videos) so you can replace them with an audio-only
version in one click.

> **No DRM circumvention.** YouDrop reads public playlist metadata only. Audio
> retrieval is delegated to configurable *providers* (local library, `yt-dlp`, or
> an external tool you supply).

## Availability

| Platform | Status | Download |
| --- | --- | --- |
| **Windows** (x64) | ✅ Available | [YouDrop.exe](https://github.com/Batwee/youdrop/releases/latest/download/YouDrop.exe) |
| **Windows** (ARM64) | ✅ Available | [YouDrop-arm64.exe](https://github.com/Batwee/youdrop/releases/latest/download/YouDrop-arm64.exe) |
| **macOS** (Apple Silicon) | ✅ Available | [YouDrop-macos-universal.zip](https://github.com/Batwee/youdrop/releases/latest/download/YouDrop-macos-universal.zip) |
| **Linux** | ⏳ Not released yet | — |

The links above always point to the latest release, so a single click downloads the
right build for your platform. The macOS build is a universal binary (Apple Silicon
+ Intel), but only **Apple Silicon** is confirmed — **Intel is not confirmed**. The
macOS download is a `.zip` containing **YouDrop.app**: unzip it and drag the app into
*Applications*. The app is not notarized, so macOS blocks the first launch: try to
open it, click **Done** on the warning, then go to **System Settings → Privacy &
Security**, scroll all the way down and click **Open Anyway**. You can also build
from source on any platform (see [Build](#build)).

## How it works

1. **Metadata** (`youtube.rs`) — the playlist is resolved **from its link**
   (`https://www.youtube.com/playlist?list=…`, or just the ID). `yt-dlp` lists it
   (`--flat-playlist --dump-single-json`, **no download**) and the app extracts the
   title, artists, duration and video ID of each item. No credentials needed.
2. **Audio resolution** (`provider/`, `matcher.rs`, `query.rs`) — the
   `AudioSourceProvider` trait makes sources interchangeable. Candidates are ranked
   by a **match score** (title, artists, duration) that penalizes `remix`, `live`,
   `edit`, etc. Queries are tried in three passes: **title + artist as-is**, then
   **without parentheses** (`feat.`, `remastered`…), then **title only**. The title
   and description are also checked for **clip markers** (*clip*, *music video*,
   *official video*, …). A clip is still downloaded but **flagged**, so you can
   search again in **audio-only** mode (YouTube Music) and replace it.
3. **Tags** (`tagger.rs`, `fs_organizer.rs`) — normalized renaming, ID3v2 / Vorbis
   tags, cover art, then a `report.json`.

Everything runs on a bounded pool (`tokio`) with rate limiting, exponential-backoff
retries and clean cancellation.

## Requirements

- Rust stable (≥ 1.82) — to build from source.
- **`yt-dlp`** and **`ffmpeg`** on the `PATH`: `yt-dlp` lists the playlist
  (metadata) and downloads the audio. YouTube also needs a **JavaScript runtime** —
  **Deno** is enabled by default — otherwise extraction fails (`HTTP 403`).
- **At least one audio source configured** (see
  [Environment variables](#environment-variables)): without a provider, the
  pipeline stops with an explicit message.

## Build

```bash
cargo build --release
# binary: target/release/youdrop(.exe)
```

## GUI

Launch the binary **without** `--url`:

```bash
youdrop
```

The dark, minimalist interface lets you **paste a YouTube playlist link**, then set
the output folder, format, naming, layout and concurrency, follow live progress and
cancel at any time. A **"Load a demo playlist"** button lets you try the UI without
a network connection.

## CLI

Passing `--url` switches to automated (headless) mode:

```bash
youdrop --url "https://www.youtube.com/playlist?list=PLxxxxxxxxxxxxxxxx" --out ./out

# Full control
youdrop \
  --url "https://www.youtube.com/playlist?list=PLxxxxxxxxxxxxxxxx" \
  --out "D:/Music" \
  --format flac \
  --concurrency 4 \
  --naming index \
  --layout artist-album \
  --ascii
```

| Option | Default | Description |
| --- | --- | --- |
| `-u, --url <URL>` | — | YouTube playlist link (or its ID). |
| `-o, --out <DIR>` | `./out` | Root folder; the playlist folder is created inside. |
| `-f, --format <FORMAT>` | `mp3` | `mp3`, `flac`, `wav` or `original` (no transcoding: the extension follows the source). |
| `-c, --concurrency <N>` | `4` | Tracks processed at the same time (bounded to `1..=8`). |
| `--naming <SCHEME>` | `index` | `index` (`01 - Artist - Title`) or `date` (`YYYYMMDD - Artist - Title`). |
| `--layout <LAYOUT>` | `flat` | `flat`, `artist`, `album` or `artist-album`. |
| `--ascii` | off | Transliterate file names to ASCII. |
| `--no-cover` | off | Do not embed cover art. |
| `--overwrite` | off | Overwrite existing files (otherwise they are skipped). |

Exit codes: `0` success, `1` at least one track failed, `2` missing arguments,
other codes on blocking errors.

## Environment variables

| Variable | Role |
| --- | --- |
| `YOUDROP_YTDLP` | `yt-dlp` binary (name or path), used to list the playlist **and** download. Default `yt-dlp`; an **empty** value disables the download provider. |
| `YOUDROP_LOCAL_INDEX` | Folder of a local audio library to index (`local-index` provider). |
| `YOUDROP_EXTERNAL_SEARCH_CMD` | Search command for an external tool. |
| `YOUDROP_EXTERNAL_FETCH_CMD` | Fetch command for an external tool. |
| `RUST_LOG` | Log level (e.g. `RUST_LOG=debug`). Default: `info`. |

The `yt-dlp`, `local-index` and `external-cli` providers can be combined; the local
index takes priority, then `yt-dlp`, then the external tool.

## Audio sources (providers)

All sources implement the `AudioSourceProvider` trait (`resolve`, then `fetch`) and
are **interchangeable**.

### `yt-dlp` — Internet download (enabled by default)

Fetches audio at **maximum quality** through `yt-dlp` (YouTube Music search, then
audio extraction with `ffmpeg`). The provider is registered automatically when the
`yt-dlp` binary responds; otherwise it is simply ignored. This provider can also
restrict a search to **audio-only** versions, which is what the "Replace" action
uses on a detected clip.

```bash
# Requirements: yt-dlp + ffmpeg on the PATH, plus a JS runtime (Deno) for YouTube
pip install -U yt-dlp        # or winget install yt-dlp ; brew install yt-dlp ffmpeg
winget install DenoLand.Deno # JS runtime required by yt-dlp for YouTube

# Custom binary, or disabled provider:
set YOUDROP_YTDLP=C:\tools\yt-dlp.exe   # Windows
set YOUDROP_YTDLP=                      # disables the provider
```

### `local-index` — local library

```bash
set YOUDROP_LOCAL_INDEX=D:\Music          # Windows (cmd)
export YOUDROP_LOCAL_INDEX=~/Music        # macOS / Linux
```

The folder is scanned recursively; existing tags build the candidates. Files are
**copied** (never moved).

### `external-cli` — external tool

You provide two command templates, run through the system shell (`cmd /C` on
Windows, `sh -c` elsewhere).

**Search** — must print one candidate per line, tab-separated:

```
title<TAB>artist<TAB>duration_in_ms_or_s<TAB>locator
```

**Fetch** — must produce a file at `{out}` from the `{locator}`.

Placeholders: `{title}`, `{artist}`, `{album}`, `{index}`, `{query}`, `{isrc}`
(search); `{locator}`, `{out}`, `{ext}` (fetch).

```bash
export YOUDROP_EXTERNAL_SEARCH_CMD='my-tool search --q "{query}"'
export YOUDROP_EXTERNAL_FETCH_CMD='my-tool get --id {locator} --out {out}'
```

## Output layout

```
<Chosen folder>/
└── <Playlist name>/
    ├── 01 - Artist - Title.mp3
    ├── 02 - Artist - Title.mp3
    └── report.json
```

- Normalized file names: forbidden characters (Windows/macOS) removed, reserved
  Windows names (`CON`, `NUL`, `LPT1`…) neutralized, lengths capped.
- Optional sub-folders: `Artist/`, `Album/` or `Artist/Album`.
- `report.json` lists each track with its status (`success` or `failed`), the
  `is_clip` flag, the chosen source, the match score and, if relevant, a failure
  reason (`no_source`, `below_threshold`, `fetch_failed`, `tagging_failed`,
  `low_bitrate`, `unsupported_format`, `cancelled`, `provider_unavailable`).

## Tests

```bash
cargo test
```

The suite covers path sanitization, match scoring (`matcher`), clip detection, tag
writing (`tagger`), YouTube playlist parsing (`youtube`), query fallbacks
(`query`), the `yt-dlp` provider, pipeline orchestration and CLI argument parsing.

## Disclaimer

This software is provided for **personal use**, on content you have the right to
use. You are responsible for how you use it, for complying with the laws that
apply to you and with the terms of service of any website or service you access
with it. YouDrop ships without any content and does not endorse or encourage any
use that breaks those terms or infringes third-party rights.

## Licence

GPL-3.0-or-later — see the project notice.

---

## Résumé (français)

YouDrop est une petite application de bureau (Rust, un seul exécutable) : collez le
**lien d'une playlist YouTube** et elle construit un dossier audio propre — fichiers
renommés, taggés (ID3v2 / Vorbis), pochette intégrée et rapport `report.json`.

Elle **signale aussi les clips** (vidéos musicales) détectés dans le titre ou la
description, avec un bouton **« Remplacer (audio) »** qui relance la recherche du
même morceau en version **audio uniquement** (YouTube Music).

Aucun contournement de DRM : l'outil ne lit que des **métadonnées** publiques et
délègue la récupération audio à des *providers* configurables (`yt-dlp`,
bibliothèque locale, ou outil externe que vous fournissez). Il faut `yt-dlp` +
`ffmpeg` sur le `PATH` (et un runtime JS, Deno, pour YouTube) et au moins une source
audio configurée.

Interfaces : graphique (sans `--url`) ou ligne de commande (`--url`). Sortie :
un dossier par playlist, des pistes nommées `01 - Artiste - Titre.ext` et un
`report.json`. Licence GPL-3.0-or-later.

Disponibilité : les exécutables Windows `.exe` et macOS (Apple Silicon) sont
téléchargeables en un clic depuis la page **Releases** (voir le tableau
« Availability ») ; **Apple Silicon** est confirmé, **Intel** non confirmé ; Linux
pas encore publié (compilation depuis les sources possible).

L'usage est de votre responsabilité : respectez les lois applicables et les
conditions d'utilisation des services que vous interrogez, sur des contenus que
vous êtes en droit d'utiliser.

---

Développé par Baptiste Garay (Montpellier — enseignant en informatique, développeur, maintenance informatique).
