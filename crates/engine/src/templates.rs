//! Curated `.loreignore` presets for academic research datasets, game development, and general projects.

/// Preset category for initializing `.loreignore` in a new Lore repository.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum IgnorePreset {
    #[default]
    AcademicDataset,
    GameUnreal,
    General,
    Empty,
}

impl IgnorePreset {
    /// Human-readable label for UI selection.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::AcademicDataset => "Academic Research & ML Dataset",
            Self::GameUnreal => "Game Dev & Unreal Engine",
            Self::General => "General Local Project",
            Self::Empty => "Minimal (No Rules)",
        }
    }

    /// Short description of what the preset ignores.
    #[must_use]
    pub const fn summary(self) -> &'static str {
        match self {
            Self::AcademicDataset => {
                "Ignores Python caches, Jupyter checkpoints, temp training logs, and OS junk while tracking images/CSVs/weights."
            }
            Self::GameUnreal => "Ignores Intermediate/, Saved/, DerivedDataCache/, and IDE caches while tracking Content/ assets & source.",
            Self::General => "Ignores OS thumbnails, temporary swap files, and build outputs.",
            Self::Empty => "Creates a clean repository without an initial .loreignore file.",
        }
    }

    /// Returns the `.loreignore` file contents, or `None` for [`IgnorePreset::Empty`].
    #[must_use]
    pub const fn content(self) -> Option<&'static str> {
        match self {
            Self::AcademicDataset => Some(
                "# LoreCraft Preset: Academic Research & ML Dataset\n\
                 __pycache__/\n\
                 *.py[cod]\n\
                 .ipynb_checkpoints/\n\
                 .pytest_cache/\n\
                 .mypy_cache/\n\
                 .venv/\n\
                 venv/\n\
                 wandb/\n\
                 runs/\n\
                 *.tmp\n\
                 *.bak\n\
                 .DS_Store\n\
                 Thumbs.db\n",
            ),
            Self::GameUnreal => Some(
                "# LoreCraft Preset: Game Dev & Unreal Engine\n\
                 Binaries/\n\
                 Build/\n\
                 DerivedDataCache/\n\
                 Intermediate/\n\
                 Saved/\n\
                 .vs/\n\
                 .idea/\n\
                 *.sln\n\
                 *.suo\n\
                 *.tmp\n\
                 .DS_Store\n\
                 Thumbs.db\n",
            ),
            Self::General => Some(
                "# LoreCraft Preset: General Local Project\n\
                 target/\n\
                 build/\n\
                 dist/\n\
                 *.tmp\n\
                 *.swp\n\
                 .DS_Store\n\
                 Thumbs.db\n",
            ),
            Self::Empty => None,
        }
    }
}
