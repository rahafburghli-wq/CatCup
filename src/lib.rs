mod editor;
mod media_engine;

pub use editor::CatCup;

#[cfg(target_os = "android")]
#[no_mangle]
fn android_main(app: winit::platform::android::activity::AndroidApp) {
    use android_logger::Config;
    use log::LevelFilter;

    android_logger::init_once(
        Config::default().with_max_level(LevelFilter::Info)
    );

    // android-activity 0.6.1+ gives ndk-context the Application rather than Activity.
    // robius-file-picker needs the actual Activity to launch Android's document picker.
    if let Err(error) = unsafe { robius_android_env::set_activity(app.activity_as_ptr()) } {
        log::error!("Could not register the Android Activity for file pickers: {error}");
    }

    let media_storage_dir = app
        .internal_data_path()
        .unwrap_or_else(|| std::path::PathBuf::from("."))
        .join("catcup")
        .join("media");

    let options = eframe::NativeOptions {
        android_app: Some(app),
        ..Default::default()
    };

    if let Err(error) = eframe::run_native(
        "CatCup",
        options,
        Box::new(move |_creation_context| Ok(Box::new(CatCup::with_media_dir(media_storage_dir)))),
    ) {
        log::error!("CatCup stopped: {error}");
    }
}
