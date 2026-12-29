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
