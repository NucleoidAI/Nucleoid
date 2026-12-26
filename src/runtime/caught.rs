use crate::error::Error;
use crate::runtime::Runtime;

const NO_CAUGHT_ERROR: &str = "No caught error to rethrow";

impl Runtime {
    pub(crate) fn catching<T>(&mut self, error: Error, handle: impl FnOnce(&mut Self) -> T) -> T {
        self.caught.push(error);
        let handling = self.caught.len();
        debug_assert!(handling <= self.depth + 1);
        let handled = handle(self);
        debug_assert_eq!(self.caught.len(), handling);
        let _: Option<Error> = self.caught.pop();
        handled
    }

    #[must_use]
    pub(crate) fn rethrown(&self) -> Error {
        self.caught
            .last()
            .cloned()
            .unwrap_or_else(|| Error::type_error(NO_CAUGHT_ERROR))
    }
}
