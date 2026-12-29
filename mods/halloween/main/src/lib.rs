//! Unknown's Halloween: the order in which the parts start.
use hw_base::prelude::*;
use hw_base::{ENABLED, GUID, NAME, REPO_NAME, VERSION};

pub fn load() {
    let on = ENABLED.get();
    if on {
        hw_base::start();
        #[cfg(feature = "looks")]
        hw_looks::start();
        #[cfg(feature = "candy")]
        hw_candy::start();
        #[cfg(feature = "play")]
        hw_play::start();
        #[cfg(feature = "spooks")]
        hw_spooks::start();
        // the maps need Atlas; it has started before us
        let atlas = atlas_parts::start();
        #[cfg(feature = "hollowmere")]
        if atlas { hw_hollowmere::start(); }
        #[cfg(feature = "maps")]
        if atlas { hw_maps::start(); }
        common::guest_options::guard_them("Halloween");
        common::collective::show(GUID, || Some(format!("<color=#FF7518>{NAME}</color> v{}", VERSION.rich())));
        info!("[Halloween] {} patches", il2::hook::install_all());
        info!("[Halloween] {NAME} {VERSION} loaded{}.", if atlas { "" } else { " (Unknown's Atlas missing: no Hollowmere Manor)" });
    } else { info!("[Halloween] {NAME} {VERSION}: Enabled=false - patches NOT applied."); }
    il2::host::register_in_manager(ENABLED.setting(), on, Color::rgb(1.0, 0.46, 0.09), common::REPO_OWNER, REPO_NAME, VERSION.0);
}
