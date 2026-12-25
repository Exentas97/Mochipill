// new versions come with a new package, not by themselves
pub struct Updater;

impl Updater {
    pub fn start(_wake: impl Fn() + Send + 'static) -> Self {
        Self
    }

    pub fn version(&self) -> Option<[u32; 3]> {
        None
    }

    pub fn install(&self) -> bool {
        false
    }
}
