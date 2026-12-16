// Geometry and palette adapted from RetroPCP's PokeLA-Victor (runtime/ui/launcher.mm, option_rows.mm).
const X_ID: u64 = 0x0004_0000_0005_5D00;
const Y_ID: u64 = 0x0004_0000_0005_5E00;
const VERSION_STR: &str = concat!("v", env!("CARGO_PKG_VERSION"));
const PROJECT_URL: &str = "https://github.com/retropcp/PokeXY-Victor";

const INK: Color32 = Color32::from_rgb(21, 19, 39);
const TOPBAR_BG: Color32 = Color32::from_rgba_premultiplied(22, 19, 37, 247);
const BOTTOMBAR_BG: Color32 = Color32::from_rgba_premultiplied(20, 17, 34, 185);
const CARD: Color32 = Color32::from_rgb(37, 32, 57);
const PANEL_BG: Color32 = Color32::from_rgba_premultiplied(37, 32, 57, 218);
const SETTINGS_BG: Color32 = Color32::from_rgba_premultiplied(22, 19, 37, 240);
const TEXT: Color32 = Color32::from_rgb(255, 248, 241);
const SOFT: Color32 = Color32::from_rgb(224, 215, 232);
const MUTED: Color32 = Color32::from_rgb(185, 174, 204);
const LILAC: Color32 = Color32::from_rgb(189, 174, 255);
const TEAL: Color32 = Color32::from_rgb(64, 209, 201);
const GREEN: Color32 = Color32::from_rgb(74, 208, 138);
const ERR_RED: Color32 = Color32::from_rgb(255, 138, 112);
const BORDER: Color32 = Color32::from_rgb(67, 63, 85);

const BLUE: Color32 = Color32::from_rgb(102, 188, 255);
const BLUE_HI: Color32 = Color32::from_rgb(163, 220, 255);
const BLUE_SHADOW: Color32 = Color32::from_rgb(42, 95, 155);

const RED: Color32 = Color32::from_rgb(255, 115, 134);
const RED_HI: Color32 = Color32::from_rgb(255, 178, 188);
const RED_SHADOW: Color32 = Color32::from_rgb(142, 55, 67);

#[derive(Clone, Copy)]
struct Theme {
    accent: Color32,
    accent_hi: Color32,
    shadow: Color32,
    red: bool,
}

impl Theme {
    fn of(red: bool) -> Self {
        if red {
            Self { accent: RED, accent_hi: RED_HI, shadow: RED_SHADOW, red: true }
        } else {
            Self { accent: BLUE, accent_hi: BLUE_HI, shadow: BLUE_SHADOW, red: false }
        }
    }
}

fn edition(id: u64) -> Option<(&'static str, Color32)> {
    match id {
        X_ID => Some(("Pokémon X", BLUE)),
        Y_ID => Some(("Pokémon Y", RED)),
        _ => None,
    }
}

// Title metadata from https://hax0kartik.github.io/3dsdb/static.html
fn is_v15(id: u64, version: u16) -> bool {
    matches!((id, version), (X_ID, 5232) | (Y_ID, 5216))
}

#[test]
fn victor_editions() {
    assert_eq!(edition(X_ID).unwrap().1, BLUE);
    assert_eq!(edition(Y_ID).unwrap().1, RED);
    assert!(is_v15(X_ID, 5232));
    assert!(is_v15(Y_ID, 5216));
    assert!(!is_v15(Y_ID, 5232));
    assert!(!is_v15(X_ID, 5216));
    assert!(edition(0).is_none());
    assert!(edition(0x0004_000E_0005_5E00).is_none());
}

include!("widgets.rs");
include!("option_rows.rs");
include!("settings_ui.rs");
include!("home.rs");
include!("tabs.rs");
