use std::borrow::Cow;

use gpui_kit::{AssetSource, Result, SharedString};

/// Only bundle the few extra icons used by this app on top of GPUI Kit's default icon set,
/// rather than embedding all 1800+ icons (~7 MB of SVGs + lookup tables).
pub struct AppAssets;

const EXTRA_ICONS: &[(&str, &[u8])] = &[
    ("icons/git-branch.svg", include_bytes!("../assets/icons/git-branch.svg")),
    ("icons/git-branch-plus.svg", include_bytes!("../assets/icons/git-branch-plus.svg")),
    (
        "icons/git-commit-horizontal.svg",
        include_bytes!("../assets/icons/git-commit-horizontal.svg"),
    ),
    ("icons/git-merge.svg", include_bytes!("../assets/icons/git-merge.svg")),
    ("icons/clock.svg", include_bytes!("../assets/icons/clock.svg")),
    ("icons/box.svg", include_bytes!("../assets/icons/box.svg")),
];

impl AssetSource for AppAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if let Some((_, bytes)) = EXTRA_ICONS.iter().find(|(p, _)| *p == path) {
            return Ok(Some(Cow::Borrowed(*bytes)));
        }
        gpui_kit::assets::Assets.load(path)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut names = gpui_kit::assets::Assets.list(path)?;
        for (p, _) in EXTRA_ICONS {
            if p.starts_with(path) {
                names.push((*p).into());
            }
        }
        Ok(names)
    }
}
