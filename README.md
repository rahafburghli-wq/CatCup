# CatCup

**CatCup is a free, Android-first video editor written in Rust.** The goal is to combine a fast mobile editing workflow with the precision of a professional multi-track editor.

This repository is being migrated to a Rust-only application using **eframe 0.31**. The Android app uses NativeActivity; there is no Kotlin or Java application layer.

## Current milestone

The editor now has additional working foundations:

- A Rust-native media playback pipeline via `alhazen-core`, using Android MediaCodec when available on the device and a BGRA frame output for the egui preview.
- Source duration and dimensions are detected when a preview player opens successfully.
- Playback and pause controls use the media player instead of being purely visual placeholders.
- Project save/open uses `.catcup` project documents containing the timeline, track layout, keyframes, clip effects, playhead, zoom, media references and export preferences.
- Local autosave recovery restores the most recent editing session after restarting CatCup; Ctrl+Z and Ctrl+Y shortcuts are available for editing history.
- Imported media is copied into CatCup's private app storage so project references do not rely on temporary picker-cache files.
- Basic timeline undo/redo and drag-to-reposition clips.


The Rust workspace currently includes:

- An eframe-based editing workspace with a dark CatCup theme.
- Android-native video selection using the system media picker. The desktop picker also lists a wide range of containers and video extensions: MP4, M4V, MOV, AVI, MKV, WebM, WMV, FLV, 3GP, MPEG, TS, MTS, MXF, VOB, OGV, and additional formats.
- Video and audio media copied into CatCup-managed local storage for project reuse.
- Separate audio importing for common formats, with clips placed on audio lanes.
- Actual playback compatibility depends on the container, codec and decoder available to the device; the media engine selects Android MediaCodec when it can and reports unsupported inputs.
- A multi-lane timeline model with video and audio track rows.
- An Export Settings panel with 30/60/90/120/240 FPS choices, landscape/portrait/square resolution presets and custom dimensions.
- Export format choices for MP4, MKV, MOV, WebM, AVI, GIF, and audio-only MP3/WAV.
- Video/audio codec selection, automatic/hardware/software encoder preference, quality, bitrate, sample rate, channel layout, filename, and audio inclusion controls.
- Add-to-timeline, clip selection, segment trimming controls, split-at-playhead, delete, horizontal/vertical clip movement and 100 ms snapping.
- Per-clip speed, volume and mute controls, plus preview-side brightness, contrast, saturation, fade-in/fade-out, text overlays, crop masks, green-screen keying, scale/position/opacity and animated transform keyframes.
- A Rust desktop entry point for development and UI iteration.
- A cargo-apk2 workflow that builds an Android APK for ARM64.

**The multi-clip compositor, audio mixer and export/encoding engine are still unfinished.** Playback currently previews a selected source clip; per-clip color, fade, speed, volume, crop, chroma-key, transform, text and keyframe controls are applied to that preview, not to a completed output file. Overlapping clips are not yet composited together. Export settings are configurable, but Start export remains disabled until a real render pipeline is integrated. A `.catcup` project file stores references to media copied into CatCup's private storage; to move a project to another device, transfer the referenced media files too.

## Technology

- Rust 2021
- eframe / egui 0.31
- Android NativeActivity via winit
- robius-file-picker for native video import
- cargo-apk2 for APK packaging
- Android minimum API level 26

## Build for desktop

Install Rust stable, then run:

```bash
cargo run --bin catcup-desktop
```

## Build Android APK

Install the Android NDK, add the ARM64 Android Rust target, and install cargo-apk2:

```bash
rustup target add aarch64-linux-android
cargo install cargo-apk2 --locked
cargo apk2 build --target aarch64-linux-android --lib
```

This creates a debug-signed APK for device testing. A separately signed release build will require a private release keystore configured through protected CI secrets; do not commit signing keys to the repository.

GitHub Actions builds the Android debug APK on pushes and pull requests to `main`, and uploads it as the `CatCup-Android-debug-APK` workflow artifact.

## Roadmap

1. **Media foundation:** duration/codec probing and hardware-accelerated video preview.
2. **Render engine:** non-destructive trim, multi-clip composition and MP4 export.
3. **Timeline editing:** drag-and-drop clip placement, ripple editing, snapping, undo/redo and project save/restore.
4. **Motion graphics:** keyframes, bezier curves, transforms, masks, transitions and compositing.
5. **Audio:** multi-track audio, waveform generation, voiceover, mixing and audio effects.
6. **Creative tools:** color grading, LUTs, chroma key, subtitles and optional AI-assisted tools.

## Product principles

- Core editing and exporting should be free.
- No forced watermark.
- Local-first editing; media stays on the device unless the user chooses to share it.
- Optimize for a broad range of Android phones, not only flagship devices.
- No fake controls: features are marked as planned until their engine is implemented.
