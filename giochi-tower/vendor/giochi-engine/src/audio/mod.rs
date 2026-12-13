//! Audio playback on top of SDL2's mixer, with master/SFX/music/UI buses.

pub mod mixer;
pub mod sound;

pub use mixer::{mixer_version, AudioSystem, AUDIO_ENV};
pub use sound::{
    clamp_volume, effective_volume, Bus, MusicHandle, MusicState, SoundHandle, CHUNK_SIZE,
    LOOPS_INFINITE, MAX_VOLUME, MIXING_CHANNELS, SAMPLE_RATE,
};
