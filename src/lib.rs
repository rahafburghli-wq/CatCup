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

    let options = eframe::NativeOptions {
        android_app: Some(app),
        ..Default::default()
    };

    if let Err(error) = eframe::run_native(
        "CatCup",
        options,
        Box::new(|_creation_context| Ok(Box::new(CatCup::new()))),
    ) {
        log::error!("CatCup stopped: {error}");
    }
}
