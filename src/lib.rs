//! Backend de `youdrop`.
//!
//! Ce crate ne produit volontairement **aucune chaîne destinée à l'affichage** :
//! la résolution, le matching, le taggage et l'organisation sur disque renvoient
//! des structures typées ([`error::Error`], [`report::TrackStatus`],
//! [`report::FailureReason`]). La localisation est centralisée dans `src/ui.rs`
//! et `src/cli.rs`.
//!
//! Rappel de conception : les plateformes de diffusion protègent leurs flux.
//! Ce crate ne contient **aucun** mécanisme de contournement ; la résolution
//! audio passe uniquement par des [`provider::AudioSourceProvider`] configurables
//! (index local, outil externe, yt-dlp…).

pub mod config;
pub mod error;
pub mod fs_organizer;
pub mod matcher;
pub mod models;
pub mod pipeline;
pub mod provider;
pub mod query;
pub mod report;
pub mod tagger;
pub mod youtube;

pub use error::{Error, Result};
