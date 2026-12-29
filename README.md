# CatCup

**CatCup 0.2.0-rc.1 — Android preview release candidate**

CatCup is a free, local-first video editor built in Rust. This release candidate focuses on an Android-first, CapCut-inspired editing workspace with an always-visible preview, a multi-lane timeline and a lower tool dock.

> **Release status:** the Android package builds and passes APK alignment/signature verification. This is not yet a complete public release: the multi-track render/compositing pipeline, final video/audio exporter, and several advanced/AI engines are still unfinished. See [RELEASE_STATUS.md](RELEASE_STATUS.md) for an honest feature checklist.

## Included in this candidate

- Phone-first editor workspace: persistent video preview, timeline lanes, compact project header, undo/redo, save and tool dock.
- Media import for video, photos and audio using Android's document picker. Selected source media is copied to CatCup's private storage.
- Rust media preview through `alhazen-core`, using Android MediaCodec when the source/decoder combination supports it.
- Multiple video/audio track rows, clip selection, split, delete, duplicate, copy/paste, copy/paste style, track reassignment, touch timeline repositioning with 100 ms snapping, sequence index, timeline bookmarks and favorite layers.
- Clip settings for trim-in/out, speed, volume, mute, fades, brightness, contrast, saturation, crop, green-screen key strength, scale, position, opacity and transform keyframes.
- Text/caption overlays with size and position controls, gradient fill, outline and drop shadow; emoji stickers; basic color looks.
- Project autosave/recovery, `.catcup` project open/save, and undo/redo history.
- Export profile controls for MP4/MKV/MOV/WebM/AVI/GIF and MP3/WAV, output resolution, custom dimensions, 30/60/90/120/240 FPS, codecs, bitrate, quality, audio sample rate and channels.

## Important limitations

- **Export does not render a finished file yet.** Export settings are stored, but the final compositor, multi-track audio mixer, encoder and output hand-off still need to be completed. The export action is deliberately disabled rather than pretending a file was produced.
- The preview is currently a selected-source preview; it is not a finished real-time composite of every overlapping timeline layer.
- Multi-track audio editing is not a final mixer. Imported audio can be organized as a layer, and selected-source playback can be previewed, but auto-ducking, cross-talk separation, pitch control, stereo balance and enhanced voice processing are not implemented.
- Automatic captions/transcription, HSL masks, advanced transitions, shape dissolve, time-stretch quality processing, an infinite canvas and the AI generation tools are not yet integrated.
- AI avatars, script-to-video, voice cloning, beauty retouch, smart talking cut, generative removal, generative media and AI assistant/Skills require separate models or services. No AI provider, AI-credit balance or paid-credit system is connected in this build.
- This CI workflow currently produces an ARM64 Android APK only. It has not been device-tested by the maintainers on a range of Android phones, and it does not provide a Windows ARM64 package.
- Projects refer to media copied into CatCup's app-private storage. A `.catcup` project file alone does not bundle the original media for moving to another device.

## Installable Android build

Open the [latest successful CatCup Android workflow](https://github.com/rahafburghli-wq/CatCup/actions/workflows/android.yml), open its successful run, then download the `CatCup-Android-APK` artifact.

The APK is an ARM64 Android package. Its CI build is signed so Android can install it, but the default fallback signer is temporary. **A new build made with a different temporary key cannot update an installation signed by an earlier temporary key.** Back up project/media files before uninstalling an older build.

For update-compatible release signing, configure these repository Actions secrets:

- `CATCUP_RELEASE_KEYSTORE_BASE64`: base64-encoded persistent release keystore.
- `CATCUP_RELEASE_KEYSTORE_PASSWORD`: keystore password.

The keystore must contain the intended signing key. Never commit the keystore or its password to the repository. When these secrets are present, CI uses the same keystore; otherwise it creates a temporary, masked CI key for test artifacts.

## Build locally

Install Rust stable, the Android SDK/NDK, the `aarch64-linux-android` Rust target and `cargo-apk2`:

```bash
rustup target add aarch64-linux-android
cargo install cargo-apk2 --locked
cargo apk2 build --target aarch64-linux-android --lib --release
```

The package uses Android NativeActivity, has a minimum Android API level of 26, and includes the ARM64 native library.

## Product principles

- Core editing should remain free, with no forced watermark.
- Keep user media local unless the user explicitly exports or shares it.
- Do not show fake controls as completed features.
- Optimize for a broad range of Android devices, not just one phone.
