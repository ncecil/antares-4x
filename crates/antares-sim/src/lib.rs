//! Headless deterministic simulation core and data-driven content schema for Antares.

pub const SAVE_VERSION: u32 = 1;
pub const PARSECS_TO_WORLD: f32 = 60.0;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_are_valid() {
        const {
            assert!(SAVE_VERSION == 1);
            assert!(PARSECS_TO_WORLD > 0.0);
        }
    }
}
