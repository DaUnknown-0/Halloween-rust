//! Four pieces for the music of the lobby. Forgotten Fixes plays files, so they are taken out of the package into the cache.
use crate::prelude::*;

struct Piece { id: &'static str, file: &'static str, title: &'static str, by: &'static str, flags: &'static str }
const PIECES: [Piece; 4] = [
    Piece { id: "hw.dansemacabre", file: "danse_macabre.ogg", title: "Danse Macabre", by: "Saint-Saëns", flags: "" },
    Piece { id: "hw.baldmountain", file: "bald_mountain.ogg", title: "Night on Bald Mountain", by: "Mussorgsky", flags: "" },
    Piece { id: "hw.toccata", file: "toccata.ogg", title: "Toccata in D Minor", by: "Bach", flags: "" },
    Piece { id: "hw.mountainking", file: "mountain_king.ogg", title: "In the Hall of the Mountain King", by: "Grieg", flags: "tempo" },
];
static DONE: MainCell<Cell<bool>> = MainCell::new(Cell::new(false));
static NEXT: MainCell<Cell<f32>> = MainCell::new(Cell::new(0.0));
fn folder() -> std::path::PathBuf { host::path(host::Dir::BepInEx).join("cache").join("UnknownsHalloween").join("music") }
fn source(p: &Piece) -> String { format!("hw2026.music.{}", p.file) }
every_frame! { TRY @16; when { season::any() } while { !DONE.get() } {
    let t = engine::real_time();
    if t < NEXT.get() { return; }
    NEXT.set(t + 3.0);
    if host::data("UTS.Music.AddTrack").is_null() || SEASON.coming(&source(&PIECES[0])) { return; }
    DONE.set(true);
    task::spawn(async {
        let there: Vec<_> = PIECES.iter().map(|p| (p.file, crate::STORE.place(&source(p)))).collect();
        let dir = folder();
        // reading and writing 3.7 MB: not in a frame
        let found = kit::work(move || {
            if let Err(e) = std::fs::create_dir_all(&dir) { return vec![Err(e.to_string()); PIECES.len()]; }
            there.into_iter().map(|(file, place)| {
                let data = place.and_then(|p| p.read()).ok_or("is not in the asset packages")?;
                let path = dir.join(file);
                if std::fs::read(&path).is_ok_and(|old| old == data) { return Ok(path); }
                let part = dir.join(format!("{file}.tmp"));
                std::fs::write(&part, &data).and_then(|()| std::fs::rename(&part, &path)).map(|()| path).map_err(|e| e.to_string())
            }).collect::<Vec<Result<std::path::PathBuf, String>>>()
        }).await;
        let found = match found { Ok(f) => f, Err(e) => return SEASON.warn(format!("[Halloween/Music] {e}")) };
        let mut n = 0;
        for (p, path) in PIECES.iter().zip(found) {
            match path {
                Ok(path) => if season::ff::add_track(p.id, p.title, &format!("Halloween · {}", p.by), &path.to_string_lossy(), p.flags) { n += 1 },
                Err(e) => SEASON.warn(format!("[Halloween/Music] {}: {e}", p.file)),
            }
        }
        SEASON.info(format!("[Halloween/Music] {n} piece(s) added to the music manager."));
    });
} }
