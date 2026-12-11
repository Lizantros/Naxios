use iced::widget::image;
use std::path::PathBuf;

/// Total duration of 1 full loop of the Blender splash MP4 (81 frames @ 36fps = 2.25s).
pub const SPLASH_LOOP_SECS: f32 = 2.25;
/// Play 2 full loops on startup (4.50 seconds total).
pub const SPLASH_LOOPS: f32 = 2.0;
pub const SPLASH_TOTAL_SECS: f32 = SPLASH_LOOP_SECS * SPLASH_LOOPS;

/// Pre-loaded handles for the Light & Dark splash videos and the 3D Blender cube logo.
pub struct MediaAssets {
    pub light_frames: Vec<image::Handle>,
    pub dark_frames: Vec<image::Handle>,
    pub logo_cube: image::Handle,
}

macro_rules! splash_handles {
    ($dir:literal) => {
        vec![
            image::Handle::from_bytes(include_bytes!(concat!("../assets/splash/", $dir, "/frame_01.jpg")).as_slice()),
            image::Handle::from_bytes(include_bytes!(concat!("../assets/splash/", $dir, "/frame_02.jpg")).as_slice()),
            image::Handle::from_bytes(include_bytes!(concat!("../assets/splash/", $dir, "/frame_03.jpg")).as_slice()),
            image::Handle::from_bytes(include_bytes!(concat!("../assets/splash/", $dir, "/frame_04.jpg")).as_slice()),
            image::Handle::from_bytes(include_bytes!(concat!("../assets/splash/", $dir, "/frame_05.jpg")).as_slice()),
            image::Handle::from_bytes(include_bytes!(concat!("../assets/splash/", $dir, "/frame_06.jpg")).as_slice()),
            image::Handle::from_bytes(include_bytes!(concat!("../assets/splash/", $dir, "/frame_07.jpg")).as_slice()),
            image::Handle::from_bytes(include_bytes!(concat!("../assets/splash/", $dir, "/frame_08.jpg")).as_slice()),
            image::Handle::from_bytes(include_bytes!(concat!("../assets/splash/", $dir, "/frame_09.jpg")).as_slice()),
            image::Handle::from_bytes(include_bytes!(concat!("../assets/splash/", $dir, "/frame_10.jpg")).as_slice()),
            image::Handle::from_bytes(include_bytes!(concat!("../assets/splash/", $dir, "/frame_11.jpg")).as_slice()),
            image::Handle::from_bytes(include_bytes!(concat!("../assets/splash/", $dir, "/frame_12.jpg")).as_slice()),
            image::Handle::from_bytes(include_bytes!(concat!("../assets/splash/", $dir, "/frame_13.jpg")).as_slice()),
            image::Handle::from_bytes(include_bytes!(concat!("../assets/splash/", $dir, "/frame_14.jpg")).as_slice()),
            image::Handle::from_bytes(include_bytes!(concat!("../assets/splash/", $dir, "/frame_15.jpg")).as_slice()),
            image::Handle::from_bytes(include_bytes!(concat!("../assets/splash/", $dir, "/frame_16.jpg")).as_slice()),
            image::Handle::from_bytes(include_bytes!(concat!("../assets/splash/", $dir, "/frame_17.jpg")).as_slice()),
            image::Handle::from_bytes(include_bytes!(concat!("../assets/splash/", $dir, "/frame_18.jpg")).as_slice()),
            image::Handle::from_bytes(include_bytes!(concat!("../assets/splash/", $dir, "/frame_19.jpg")).as_slice()),
            image::Handle::from_bytes(include_bytes!(concat!("../assets/splash/", $dir, "/frame_20.jpg")).as_slice()),
            image::Handle::from_bytes(include_bytes!(concat!("../assets/splash/", $dir, "/frame_21.jpg")).as_slice()),
            image::Handle::from_bytes(include_bytes!(concat!("../assets/splash/", $dir, "/frame_22.jpg")).as_slice()),
            image::Handle::from_bytes(include_bytes!(concat!("../assets/splash/", $dir, "/frame_23.jpg")).as_slice()),
            image::Handle::from_bytes(include_bytes!(concat!("../assets/splash/", $dir, "/frame_24.jpg")).as_slice()),
            image::Handle::from_bytes(include_bytes!(concat!("../assets/splash/", $dir, "/frame_25.jpg")).as_slice()),
            image::Handle::from_bytes(include_bytes!(concat!("../assets/splash/", $dir, "/frame_26.jpg")).as_slice()),
            image::Handle::from_bytes(include_bytes!(concat!("../assets/splash/", $dir, "/frame_27.jpg")).as_slice()),
            image::Handle::from_bytes(include_bytes!(concat!("../assets/splash/", $dir, "/frame_28.jpg")).as_slice()),
            image::Handle::from_bytes(include_bytes!(concat!("../assets/splash/", $dir, "/frame_29.jpg")).as_slice()),
            image::Handle::from_bytes(include_bytes!(concat!("../assets/splash/", $dir, "/frame_30.jpg")).as_slice()),
            image::Handle::from_bytes(include_bytes!(concat!("../assets/splash/", $dir, "/frame_31.jpg")).as_slice()),
            image::Handle::from_bytes(include_bytes!(concat!("../assets/splash/", $dir, "/frame_32.jpg")).as_slice()),
            image::Handle::from_bytes(include_bytes!(concat!("../assets/splash/", $dir, "/frame_33.jpg")).as_slice()),
            image::Handle::from_bytes(include_bytes!(concat!("../assets/splash/", $dir, "/frame_34.jpg")).as_slice()),
            image::Handle::from_bytes(include_bytes!(concat!("../assets/splash/", $dir, "/frame_35.jpg")).as_slice()),
            image::Handle::from_bytes(include_bytes!(concat!("../assets/splash/", $dir, "/frame_36.jpg")).as_slice()),
            image::Handle::from_bytes(include_bytes!(concat!("../assets/splash/", $dir, "/frame_37.jpg")).as_slice()),
            image::Handle::from_bytes(include_bytes!(concat!("../assets/splash/", $dir, "/frame_38.jpg")).as_slice()),
            image::Handle::from_bytes(include_bytes!(concat!("../assets/splash/", $dir, "/frame_39.jpg")).as_slice()),
            image::Handle::from_bytes(include_bytes!(concat!("../assets/splash/", $dir, "/frame_40.jpg")).as_slice()),
            image::Handle::from_bytes(include_bytes!(concat!("../assets/splash/", $dir, "/frame_41.jpg")).as_slice()),
            image::Handle::from_bytes(include_bytes!(concat!("../assets/splash/", $dir, "/frame_42.jpg")).as_slice()),
            image::Handle::from_bytes(include_bytes!(concat!("../assets/splash/", $dir, "/frame_43.jpg")).as_slice()),
            image::Handle::from_bytes(include_bytes!(concat!("../assets/splash/", $dir, "/frame_44.jpg")).as_slice()),
            image::Handle::from_bytes(include_bytes!(concat!("../assets/splash/", $dir, "/frame_45.jpg")).as_slice()),
            image::Handle::from_bytes(include_bytes!(concat!("../assets/splash/", $dir, "/frame_46.jpg")).as_slice()),
            image::Handle::from_bytes(include_bytes!(concat!("../assets/splash/", $dir, "/frame_47.jpg")).as_slice()),
            image::Handle::from_bytes(include_bytes!(concat!("../assets/splash/", $dir, "/frame_48.jpg")).as_slice()),
            image::Handle::from_bytes(include_bytes!(concat!("../assets/splash/", $dir, "/frame_49.jpg")).as_slice()),
            image::Handle::from_bytes(include_bytes!(concat!("../assets/splash/", $dir, "/frame_50.jpg")).as_slice()),
            image::Handle::from_bytes(include_bytes!(concat!("../assets/splash/", $dir, "/frame_51.jpg")).as_slice()),
            image::Handle::from_bytes(include_bytes!(concat!("../assets/splash/", $dir, "/frame_52.jpg")).as_slice()),
            image::Handle::from_bytes(include_bytes!(concat!("../assets/splash/", $dir, "/frame_53.jpg")).as_slice()),
            image::Handle::from_bytes(include_bytes!(concat!("../assets/splash/", $dir, "/frame_54.jpg")).as_slice()),
        ]
    };
}

impl MediaAssets {
    pub fn load() -> Self {
        Self {
            light_frames: splash_handles!("light"),
            dark_frames: splash_handles!("dark"),
            logo_cube: image::Handle::from_bytes(
                include_bytes!("../assets/logo_cube.png").as_slice(),
            ),
        }
    }

    pub fn splash_frame(&self, dark: bool, elapsed_secs: f32) -> image::Handle {
        let frames = if dark {
            &self.dark_frames
        } else {
            &self.light_frames
        };
        let loop_pos = (elapsed_secs % SPLASH_LOOP_SECS) / SPLASH_LOOP_SECS;
        let idx = ((loop_pos * frames.len() as f32) as usize).min(frames.len() - 1);
        frames[idx].clone()
    }
}

fn theme_pref_path() -> Option<PathBuf> {
    let base = std::env::var_os("LOCALAPPDATA")
        .or_else(|| std::env::var_os("XDG_CONFIG_HOME"))
        .or_else(|| std::env::var_os("HOME"))?;
    Some(PathBuf::from(base).join("Naxios").join("theme.txt"))
}

pub fn load_dark_theme_pref() -> bool {
    theme_pref_path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .map(|s| s.trim().eq_ignore_ascii_case("dark"))
        .unwrap_or(false)
}

pub fn save_dark_theme_pref(dark: bool) {
    if let Some(p) = theme_pref_path() {
        if let Some(parent) = p.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(p, if dark { "dark" } else { "light" });
    }
}
