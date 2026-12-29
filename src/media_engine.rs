use alhazen_core::{frame::FrameFormat, Player, PlayerConfig, Source};
use std::path::PathBuf;

/// Opens local media through CatCup's Rust media pipeline.
/// Android uses the device's MediaCodec decoder when available; the output
/// is limited to the preview size so 4K sources do not need full-size CPU frames.
pub fn open_player(path: PathBuf, preview_size: (u32, u32)) -> Result<Player, String> {
    let source = Source::File(path);
    let mut config = PlayerConfig::default();
    config.autoplay = false;
    config.max_output_size = Some(preview_size);
    config.frame_formats = vec![FrameFormat::Bgra];
    Player::open(source, config).map_err(|error| error.to_string())
}
