// Geometry adapted from RetroPCP's PokeLA-Victor runtime/ui/launcher.mm.
const X_ID: u64 = 0x0004_0000_0005_5d00;
const Y_ID: u64 = 0x0004_0000_0005_5e00;
const INK: Color32 = Color32::from_rgb(21, 19, 38);
const CARD: Color32 = Color32::from_rgb(37, 34, 56);
const SOFT: Color32 = Color32::from_rgb(189, 196, 221);
const BLUE: Color32 = Color32::from_rgb(102, 188, 255);
const RED: Color32 = Color32::from_rgb(255, 115, 134);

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
    assert!(edition(0x0004_000e_0005_5e00).is_none());
}

include!("widgets.rs");
include!("home.rs");
include!("tabs.rs");
