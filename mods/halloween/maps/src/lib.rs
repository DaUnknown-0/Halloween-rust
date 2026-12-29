//! Unknown's Halloween: Ravenhollow Cemetery, the eject scenes.
mod ejects;
mod map;
mod ritual;
mod sound;
mod world;

/// The cemetery, with Atlas only. The scenes of the exile and the bowl of candy need no start.
pub fn start() {
    hw_base::options::ravenhollow();
    ritual::start();
    world::start();
    map::register();
}
