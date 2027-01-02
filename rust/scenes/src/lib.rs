//! scenes: part of the Rust rewrite of 模仿者小工具 (see docs/dev/research/rust-plan-2026-11-18.md).
//!
//! The spike: 星河许愿 drawn on the graphics chip. A scene is seeded so it looks as players know it from
//! the Python app (`pyrand` gives Python's random numbers), builds a list of shapes per
//! frame (`prim`), and `gpu` shades every pixel of every shape in WGSL.
#![forbid(unsafe_code)]

pub mod cyber;
pub mod angel;
pub mod button;
pub mod draw;
pub mod equation;
pub mod fluffy;
pub mod lyre;
pub mod gpu;
pub mod ice;
pub mod play;
pub mod prim;
pub mod render;
pub mod pyrand;
pub mod stars;
pub mod lace;
pub mod classic;
pub mod claw;
pub mod neon;
pub mod marks_kit;
pub mod np;

/// The overlay's look for a scene key: a scene that draws its own marks brings its look (claw,
/// lyre, classic), 玫瑰花边, 冰蓝极光 and 星河许愿 only colour the shared ones; 香槟 is 天使's now; anything else
/// (随机 not yet settled, 不放, a scene that is gone) has 经典's, the default. `assets`: blacklist_detect/assets (claw's
/// role picture).
pub fn look(key: &str, assets: &std::path::Path) -> overlay::Look {
    match key {
        "lyre" => lyre::hook::look(),
        "angel" | "champagne" => angel::hook::look(),
        "cyber" => cyber::hook::look(),
        "equation" => equation::hook::look(),
        "fluffy" => fluffy::hook::look(),
        "neon" => neon::hook::look(),
        "claw" => claw::hook::look(assets.to_path_buf()),
        "lace" | "ice" | "stars" => overlay::look_for(key),
        _ => classic::hook::look(),
    }
}
