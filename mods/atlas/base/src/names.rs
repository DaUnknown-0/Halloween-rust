//! What rooms and tasks are called on a map, in every line the game writes.
use crate::place;
use common::written::{append_line, length, rewrite};
use game::*;
use il2::prelude::*;
use std::rc::Rc;

pub fn room(room: SystemTypes) -> Option<String> { place::map().rooms.iter().find(|r| r.room == room).map(|r| r.name.clone()) }
pub fn task(task: TaskTypes) -> Option<String> { place::map().task_names.get(&task).cloned() }
patch! { ROOM = TranslationController::M_GetString, (this: TranslationController, id: SystemTypes) -> (r: Str); while { place::active() } postfix { if let Some(n) = room(id) { r = Str::new(&n); } } }
patch! { TASK = TranslationController::M_GetString_TaskTypes, (this: TranslationController, id: TaskTypes) -> (r: Str); while { place::active() } postfix { if let Some(n) = task(id) { r = Str::new(&n); } } }
static KNOWN: MainCell<RefCell<Vec<(StringNames, Rc<str>)>>> = MainCell::new(RefCell::new(Vec::new()));
patch! { LANGUAGE = TranslationController::M_SetLanguage, (this: TranslationController, lang: TranslatedImageSet); postfix { KNOWN.borrow_mut().clear() } }
/// A text of the game in the language of the player.
pub fn text(id: StringNames) -> Rc<str> {
    // the task list asks several times a second
    let Some(t) = TranslationController::Instance().live() else { return "".into() };
    let mut k = KNOWN.borrow_mut();
    if let Some(e) = k.iter().find(|e| e.0 == id) { return e.1.clone(); }
    let s: Rc<str> = t.GetString_StringNames_Array(id, Arr::NULL).to_string().into();
    k.push((id, s.clone()));
    s
}

// "Divert Power to X" and "Upload Data" do not ask for the name of their task
patch! { DIVERT = DivertPowerTask::M_AppendTaskText, (this: DivertPowerTask, out: Obj); while { place::active() } state (from: i32);
    prefix { from = length(out); Run }
    postfix { if let Some(n) = task(TaskTypes::DivertPower) { let t = text(StringNames::DivertPowerTo); if let Some((p, _)) = t.split_once("{0}").filter(|p| !p.0.is_empty()) { rewrite(out, from, |l| Some(l.replace(p, &format!("{n} - ")))); } } }
}
patch! { UPLOAD = UploadDataTask::M_AppendTaskText, (this: UploadDataTask, out: Obj); while { place::active() } state (from: i32);
    prefix { from = length(out); Run }
    postfix { if let Some(n) = task(TaskTypes::UploadData) { rewrite(out, from, |l| Some([StringNames::DownloadData, StringNames::UploadData].iter().fold(l.to_string(), |l, id| { let t = text(*id); if t.is_empty() || n.contains(&*t) { l } else { l.replace(&*t, &n) } }))); } }
}
// The lights write "(%50)"
patch! { LIGHTS = ElectricTask::M_AppendTaskText, (this: ElectricTask, out: Obj); while { place::active() } state (from: i32);
    prefix { from = length(out); Run }
    postfix { rewrite(out, from, percent) }
}
fn percent(l: &str) -> Option<String> {
    let at = l.find("(%")?;
    let (n, rest) = l[at + 2..].split_once(')')?;
    (!n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())).then(|| format!("{}({n}%){rest}", &l[..at]))
}
// Tasks that are towels underneath (`foreign.rs`) would be called that
patch! { TOWEL = TowelTask::M_AppendTaskText, (this: TowelTask, out: Obj); while { place::active() } prefix {
    let Some(n) = task(this.TaskType()).filter(|n| !n.is_empty() && this.name().to_string().starts_with("Atlas_")) else { return Run };
    let (done, begun) = (this.IsComplete(), this.taskStep() > 0);
    let steps = if this.ShowTaskStep() && this.MaxStep() > 1 { format!(" ({}/{})", this.taskStep(), this.MaxStep()) } else { String::new() };
    let color = if done { "<color=#00DD00FF>" } else if begun { "<color=#FFFF00FF>" } else { "" };
    let place = TranslationController::Instance().GetString(this.StartAt());
    append_line(out, &format!("{color}{place}: {n}{steps}{}", if color.is_empty() { "" } else { "</color>" }));
    Skip
} }

#[cfg(test)]
#[test]
fn the_percent_sign_comes_last() { assert_eq!(percent("Fix Lights (%50)</color>").as_deref(), Some("Fix Lights (50%)</color>")); assert_eq!((percent("Fix"), percent("(%a)")), (None, None)); }
