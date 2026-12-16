//! Font originals shared by the screen, the PDF renderer and the installed tools.
use std::{fs, io, path::PathBuf, sync::OnceLock};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FontFile {
    Sans,
    SansBold,
    Serif,
    SerifBold,
    Invoice,
}

impl FontFile {
    pub const BODY: [Self; 4] = [Self::Sans, Self::SansBold, Self::Serif, Self::SerifBold];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Sans => "NotoSansCJKjp-Regular.otf",
            Self::SansBold => "NotoSansCJKjp-Bold.otf",
            Self::Serif => "NotoSerifCJKjp-Regular.otf",
            Self::SerifBold => "NotoSerifCJKjp-Bold.otf",
            Self::Invoice => "NotoSansJP-Regular.otf",
        }
    }

    pub fn body_file(name: &str) -> Option<Self> {
        Self::BODY.into_iter().find(|font| font.name() == name)
    }

    /// Installed tools share a fonts directory beside their executables. Cargo
    /// builds in a checkout can use the same originals directly.
    pub fn bytes(self) -> io::Result<&'static [u8]> {
        static FILES: [OnceLock<Vec<u8>>; 5] = [const { OnceLock::new() }; 5];
        let cell = &FILES[self as usize];
        if let Some(bytes) = cell.get() {
            return Ok(bytes);
        }
        let directory = if let Some(dir) = std::env::var_os("OFFICE_FONT_DIR") {
            PathBuf::from(dir)
        } else {
            let exe = std::env::current_exe()?;
            let parent = exe
                .parent()
                .ok_or_else(|| io::Error::other("実行ファイルのフォルダーがありません。"))?;
            [
                parent.join("fonts"),
                parent.join("../Resources/fonts"),
                parent.join("../lib/jk-office/fonts"),
                parent.join("../share/ai-native-office-suite/fonts"),
            ]
            .into_iter()
            .find(|dir| dir.is_dir())
            .unwrap_or_else(|| {
                PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../office-pdf/assets")
            })
        };
        let path = directory.join(self.name());
        let bytes = fs::read(&path).map_err(|e| {
            io::Error::new(
                e.kind(),
                format!("同梱フォント {} を読み込めません。{e}", path.display()),
            )
        })?;
        Ok(cell.get_or_init(|| bytes))
    }
}
