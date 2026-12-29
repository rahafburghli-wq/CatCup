# CatCup 0.2.0-rc.1 — release checklist

This status is based on the current Android source and CI configuration. A feature is not considered complete merely because its tab or control is visible.

## Working foundations in this candidate

- ARM64 Android APK packaging, alignment and APK signature verification in GitHub Actions.
- Native Android document-picker entry points for video, image and audio, plus copy into app-private media storage.
- Selected-source preview/playback through the Rust media engine.
- Project document save/open, periodic local autosave and recovery.
- Undo/redo for editing changes.
- Timeline clip data model with video and audio tracks; clip selection, split, delete, duplicate, clipboard copy/paste, style copy/paste, touch repositioning with 100 ms snapping, track reassignment, Favorites and Sequence Index.
- Per-clip trim, speed, volume/mute, fades, color adjustments, crop, chroma-key strength, scale/position/opacity and transform keyframes.
- Preview-side text overlays and the text style properties: gradient fill, stroke and shadow.
- Basic filter presets, sticker characters and manual captions.
- Export-profile selection UI.

## Present but preview-only or limited

- The mobile timeline supports clip selection and horizontal touch repositioning. It is not a full precision multi-track compositor with thumbnail strips, waveform editing, ripple editing and magnetic transitions.
- Video effects, transforms, text and chroma-key parameters are preview-side settings. They are not rendered into an exported master.
- Audio imports are stored and represented on audio lanes. Full multi-track mixing, processing and final audio muxing are not ready.
- The canvas tab can change a few aspect-ratio presets for preview. It is not the requested infinite pan/zoom canvas.
- Captions can be typed manually. Automated transcription is not integrated.
- Export settings are configurable, but there is no connected final video renderer/encoder and no export file should be expected.

## Not implemented / requires additional engine or service

- Reliable all-format rendering, multi-layer composition, transitions and final file export.
- Thumbnail generation for every timeline segment, waveform editing, ripple editing, keyframe graph editor and precision handles.
- Audio time-stretch, pitch processing, stereo balance, voice enhancement, auto ducking, cross-talk separation, noise reduction and a full audio mixer.
- HSL masks, generative object removal, beauty/face retouching, subject tracking and smart talking cut.
- Automatic captions, speaker separation and scene detection.
- CapCut-style AI avatars, script-to-video, voice/voice-clone generation, generated images/music/soundscapes, AI assistant and Skills.
- AI-provider connection, AI-credit accounting or cloud model orchestration.
- Full infinite canvas and advanced transitions such as shape dissolve.
- Windows ARM64 distribution.

## Before a public stable release

1. Complete and test the video compositor and encoder, then enable Export only when it writes verified output files.
2. Build the audio mixer and synchronize it with video export.
3. Add real generated media thumbnails, waveforms, timeline trim handles, track drag/drop and stable project relinking/packaging.
4. Add automated unit/integration tests for project migration, timeline math, split/trim, persistence and export output.
5. Test install/import/playback/edit/save/reopen/export on multiple Android devices and Android versions.
6. Configure a persistent release keystore in GitHub Actions secrets and publish signed, update-compatible release APKs.
7. Integrate optional AI models/services only after provider configuration, consent, credits and privacy controls are implemented.

**No stable-release claim:** this candidate is a buildable preview of the editor shell and local editing foundations, not yet a complete CapCut replacement.
