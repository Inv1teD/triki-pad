pub trait Host: Send + Sync + 'static {
    fn apps(&self) -> Vec<(String, String)>;
    fn icon(&self, target: &str, size: u32) -> Option<(u32, u32, Vec<u8>)>;
    fn pick_file(&self) -> Option<String>;
}

pub struct SystemHost;

impl Host for SystemHost {
    fn apps(&self) -> Vec<(String, String)> {
        triki_platform::installed_apps()
    }

    fn icon(&self, target: &str, size: u32) -> Option<(u32, u32, Vec<u8>)> {
        triki_platform::app_icon(target, size)
    }

    fn pick_file(&self) -> Option<String> {
        triki_platform::pick_file()
    }
}
