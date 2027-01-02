//! 准备案件还原 and what the lobby shows round it, for a scene that goes on round the button instead of stopping
//! beside it.

/// x, y, w, h in the stage's points.
pub type Rect = [f64; 4];

/// 准备案件还原 on the sample lobby, at the size the scenes are designed at.
pub const SAMPLE: Rect = [749.0, 759.0, 256.0, 74.0];

/// The sample lobby's button on a stage `s` times that size.
pub fn sample(s: f64) -> Rect {
    SAMPLE.map(|v| v * s)
}

/// 准备就绪: n/12, the line of words over the button.
pub fn ready_line([x, y, w, h]: Rect) -> Rect {
    [x, y - 0.68 * h, w, 0.52 * h]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ready_line_is_where_the_sample_lobby_has_it() {
        // Its ink there: 755 to 993 across, 712 to 744 down.
        let [x, y, w, h] = ready_line(SAMPLE);
        assert!(x < 755.0 && x + w > 993.0 && y < 712.0 && y + h > 744.0 && y + h < SAMPLE[1], "{x} {y} {w} {h}");
    }
}
