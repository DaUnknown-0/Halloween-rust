//! The tasks of Atlas in the costume of the manor (C# HollowmereTaskKit and HollowmereTasksA to D): which game a task is, how it is called
//! here, which pictures and words replace those of Atlas. The tables are data: a second map with the same rooms hands in its own to `dress`.
use atlas_base::games;
use atlas_base::map::Def;
use game::TaskTypes as T;
use season::dress::{art, dress, own, skin, Skin};

pub static HOLLOWMERE: &[Skin] = &[
    Skin { text: &[("CAROLS RECORDED", "SCREAMS RECORDED"), ("PLAYING", "PLAYBACK!")], ..skin(&[T::UploadData], "tapedeck", Some("Record the Screams"), &["mic", "reel", "knob", "player", "roller", "lever", "note", "meter"]) },
    Skin { text: &[("PUT THE PAPER IN THE SACK", "PUT THE TRASH IN THE BAG"), ("SACK TIED", "BAG TIED")], ..skin(&[T::EmptyGarbage], "sack", Some("Take Out the Trash"), &["open", "closed", "item0", "item1", "item2", "item3", "item4", "chute", "scene"]) },
    Skin { text: &[("MERRY AND BRIGHT", "SPOOKY AND BRIGHT")], ..skin(&[T::FixWiring], "bulbs", Some("Fix the Pumpkin Lights"), &["rail", "bulb", "dead", "cap", "box", "plug"]) },
    Skin { text: &[("WELCOME, GUEST!", "CALL SHEET SIGNED")], ..skin(&[T::SwipeCard], "signature", Some("Sign the Call Sheet"), &["book", "ink", "quill", "blotter"]) },
    Skin { text: &[("SLIDE THE PAINTING ASIDE", "SLIDE THE PORTRAIT ASIDE")], ..skin(&[T::UnlockSafe], "wallsafe", Some("Unlock the Safe"), &["safe", "open", "painting", "lamp", "book", "bookopen", "note", "dial", "sym0", "sym1", "sym2", "sym3", "sym4", "sym5"]) },
    Skin { art: &[("task_moodlight_knob.png", "task_hm_tapedeck_knob.png")], text: &[("PERFECT LIGHT", "PERFECTLY SPOOKY")], ..skin(&[T::CalibrateDistributor], "moodlight", Some("Balance the Dimmer Board"), &["base", "key", "fill", "back"]) },
    skin(&[T::ResetBreakers], "boilers", Some("Release the Boiler Pressure"), &["pipes", "gauge", "wheel", "steam"]),
    skin(&[T::DivertPower], "patchboard", Some("Route Generator Power"), &["board", "jack", "plug", "card", "lever", "plate", "icon_Balcony", "icon_Laboratory"]),
    skin(&[T::RestoreOxy], "hearth", Some("Rekindle the Hearth"), &["fireplace", "grate", "log", "basket", "matchbox", "strip", "match", "bellows", "flame"]),
    Skin { art: &[("task_darksearch_flame.png", "task_hm_hearth_flame.png")], text: &[("FIND THE SOOTY FUSE", "FIND THE BURNT FUSE"), ("LIGHTS ON", "LIGHTS UP!")], ..skin(&[T::FixLights], "darksearch", None, &["box", "fuse", "fuse_sooty", "spare_tray", "plate", "lever", "candle"]) },
    Skin {
        art: &[("task_seals_rune0.png", "task_villa_rune1.png"), ("task_seals_rune1.png", "task_villa_rune3.png"), ("task_seals_rune2.png", "task_villa_rune5.png"), ("task_seals_rune3.png", "task_villa_rune7.png"), ("task_seals_rune4.png", "task_villa_rune9.png")],
        text: &[("RUB OFF THE ICE", "WIPE OFF THE ECTOPLASM"), ("KEEP THE SEALS FREE", "KEEP THE SEALS CLEAN"), ("#bits", "#8CF56AE6")],
        ..skin(&[T::ResetReactor], "seals", None, &["circle", "seal", "ice"])
    },
    Skin { text: &[("KNOCK THE ICE OFF", "KNOCK THE WEBS OFF"), ("WE HEAR YOU", "THE CREW HEARS YOU"), ("#bits", "#E6E2D6"), ("#crack", "#F0ECE2CC")], ..skin(&[T::FixComms], "tuner", None, &["antenna", "ice", "radio", "knob"]) },
    Skin { text: &[("ORION", "THE HUNTER"), ("BIG DIPPER", "THE COFFIN"), ("GEMINI", "THE TWINS")], ..skin(&[T::ChartCourse], "dome", None, &["dome", "card"]) },
    Skin { text: &[("GOT IT!", "GOT THE SHOT!")], ..skin(&[T::StabilizeSteering], "scope", None, &["ring", "comet", "sleigh", "knob"]) },
    skin(&[T::CleanO2Filter], "sweep", None, &["shaft", "soot", "brush", "ash", "boot", "wishlist"]),
    Skin {
        art: &[("task_slidebox_rune0.png", "task_villa_rune0.png"), ("task_slidebox_rune1.png", "task_villa_rune2.png"), ("task_slidebox_rune2.png", "task_villa_rune4.png"), ("task_slidebox_rune3.png", "task_villa_rune6.png")],
        ..skin(&[T::UnlockManifolds], "slidebox", None, &["box", "lid", "bolt", "figure"])
    },
    Skin {
        text: &[("POUR AS THE CARD SAYS", "POUR AS THE RECIPE SAYS"), ("STEEPING", "THICKENING"), ("LET IT STEEP", "LET IT THICKEN"), ("READY TO TASTE", "READY FOR THE CLOSE-UP"), ("MATCH THE SAMPLE", "MATCH THE BLOOD SAMPLE"), ("PERFECT BATCH", "PERFECTLY GORY")],
        ..skin(&[T::InspectSample], "recipe", Some("Mix the Fake Blood"), &["pot", "card", "ing0", "ing1", "ing2", "ladle", "spoon", "scene", "fill", "gloss", "trivet"])
    },
    Skin {
        art: &[("task_funnel_can.png", "task_hm_funnel_can.png"), ("task_funnel_generator.png", "task_hm_funnel_generator.png"), ("task_funnel_funnel.png", "task_hm_funnel_funnel.png"), ("task_funnel_scene.png", "task_hm_handpump_scene.png")],
        text: &[("FROZEN! PULL AGAIN", "COBWEBS! PULL AGAIN")],
        ..skin(&[T::FuelEngines], "handpump", Some("Refuel the Generators"), &["pump", "handle", "can", "ice", "scene"])
    },
    skin(&[T::FixShower], "measure", Some("Water the Plants"), &["tap", "can", "pot", "plant0", "plant1", "plant2", "scene", "window", "wet"]),
    Skin { art: &[("task_snap_scene.png", "task_hm_measure_scene.png")], ..skin(&[T::PickUpTowels], "snap", Some("Feed the Plant"), &["stem", "head_open", "head_shut", "tongs", "meat", "plate"]) },
    skin(&[T::CleanToilet], "stickroast", Some("Roast Marshmallows"), &["fire", "stick", "top", "bottom", "flame", "scene"]),
    Skin { art: &[("task_pullstart_scene.png", "task_hm_handpump_scene.png")], ..skin(&[T::PutAwayPistols, T::AlignEngineOutput], "pullstart", Some("Tune the Generator"), &["engine", "grip", "choke", "gauge", "lever", "dial", "needle"]) },
    Skin { text: &[("COCOA IS SERVED", "LUNCH IS SERVED")], ..skin(&[T::PolishRuby], "orders", Some("Grab Lunch"), &["dispenser", "lever", "cup", "top0", "top1", "top2", "slip", "tray", "scene", "fill"]) },
    Skin { text: &[("ALL FOUR ARE BURNING", "THE WARD HOLDS")], ..skin(&[T::PrimeShields], "matchlight", Some("Light the Ward Candles"), &["wreath", "candle", "box", "match", "flame", "scene"]) },
    Skin {
        art: &[("task_chute_scene1.png", "task_hm_measure_scene.png"), ("task_museum_panel.png", "task_villa_panel.png")],
        text: &[("PULL OUT THE TOP ONE FIRST", "PULL OUT THE TOP PROP FIRST"), ("STUCK! ANOTHER ONE LIES ON TOP", "STUCK! SOMETHING LIES ON TOP"), ("THE CHUTE IS CLEAR", "THE PROP CHUTE IS CLEAR"), ("ALL SORTED", "BONES AND PUMPKINS SORTED")],
        ..skin(&[T::EmptyChute], "chute", Some("Clear the Prop Chute"), &["piece0", "piece1", "piece2", "hatch", "item0", "item1", "bin0", "bin1", "scene0"])
    },
    Skin { art: &[("task_wald_panel.png", "task_villa_panel.png")], text: &[("FRESH FROM THE OVEN", "TREATS FOR THE CREW")], ..skin(&[T::MakeBurger], "bake", Some("Bake Spooky Cookies"), &["board", "tray", "cutter", "raw", "done", "raw_1", "done_1", "raw_2", "done_2", "raw_3", "done_3"]) },
];

pub fn apply(d: &mut Def, large: bool) {
    dress(d, HOLLOWMERE, "hm", if large { &[] } else { &["Shields", "UpperEngine"] });
    if games::knows("funnel") {
        for p in ["can", "generator", "funnel"] { own(d, "hm", "funnel", p); }
        art(d, "funnel", "task_funnel_scene.png", "task_hm_handpump_scene.png".into());
    }
    for p in ["scene", "frost"] { own(d, "hm", "warmup", p); }
}
