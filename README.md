# CatCup

CatCup is a free, Android-first video editor project. The goal is to combine a quick social-video workflow with the deeper control of a professional timeline editor.

## Current milestone: 0.1.0

The first Android editing slice is now in the repository:

- Import a local video through Android's document picker.
- Preview the selected video with Media3 ExoPlayer.
- Set trim-in and trim-out points.
- Export the selected range as an MP4 with Media3 Transformer.
- Save completed exports to the device's Movies/CatCup folder.
- No watermark is added by CatCup.

This is an early foundation, not a finished CapCut/Premiere replacement. Multi-track editing, project save/restore, transitions, keyframes, effects, audio mixing, captions and AI tools are planned future milestones.

## Android project

- Kotlin + Jetpack Compose
- Android Gradle Plugin 9.4.1
- Gradle 9.6.0
- JDK 17
- Android SDK 36
- Media3 1.11.2 (ExoPlayer, UI and Transformer)
- Minimum Android version: API 26

## Build

With JDK 17, Android SDK 36 and Gradle 9.6.0 installed:

```bash
gradle --no-daemon :app:assembleDebug
```

The debug APK is produced at:

```
app/build/outputs/apk/debug/app-debug.apk
```

GitHub Actions also builds the debug APK on pushes and pull requests to `main`, and uploads it as a workflow artifact.

## Product principles

- Essential editing and exporting should remain free.
- No forced watermark.
- Local-first editing; media stays on the device unless a user explicitly chooses to share it.
- Optimize for a wide range of Android phones, not just flagship devices.
- Build real editing operations before adding decorative controls.

## Roadmap

1. **Core timeline:** multiple video, image, text and audio tracks; split, ripple delete, snapping and undo/redo.
2. **Motion:** keyframes, bezier curves, transforms, masks and motion blur.
3. **Creative tools:** transitions, color grading, LUTs, chroma key, audio mixing and subtitles.
4. **AI tools:** optional on-device captions and cleanup tools where device performance allows.
5. **Release quality:** project persistence, crash recovery, device testing, export presets and signed release builds.
