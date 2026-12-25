use crate::model::{Call, Reply};

// no app on linux lets others answer its calls, so none ever ring here
pub struct Calls;

impl Calls {
    pub fn start(_wake: impl Fn() + Send + 'static) -> Self {
        Self
    }

    pub fn listen(&mut self, _on: bool) {}

    pub fn reply(&self, _reply: Reply) {}

    pub fn ringing(&self) -> Option<Call> {
        None
    }
}
