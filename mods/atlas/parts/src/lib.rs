//! What a map needs to be built and played: the foundation, the minigames, what moves in the world, films and scenes. Atlas starts it for its own
//! maps, and every mod with maps starts its own copy for those.

/// False without an Atlas to be the guest of: then there are no maps.
pub fn start() -> bool {
    if !atlas_base::lead::join() { return false; }
    atlas_base::start();
    atlas_mechanics::start();
    atlas_winter::start();
    atlas_worlds::start();
    atlas_show::start();
    true
}
