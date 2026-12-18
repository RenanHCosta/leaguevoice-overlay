//! Fontes extras do Windows para nicks fora do alfabeto latino.
//!
//! A fonte padrão do egui não tem coreano, japonês, chinês nem tailandês.
//! As fontes do sistema são grandes (a chinesa tem ~19 MB), então só
//! carregamos uma quando aparece um nome que precisa dela.

use std::collections::HashSet;

use eframe::egui::{self, FontData, FontFamily};
use eframe::epaint::text::{FontInsert, FontPriority, InsertFontFamily};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Script {
    Korean,
    Japanese,
    Chinese,
    Thai,
}

fn script_of(c: char) -> Option<Script> {
    match c as u32 {
        0x1100..=0x11FF | 0x3130..=0x318F | 0xAC00..=0xD7AF => Some(Script::Korean),
        0x3040..=0x30FF | 0x31F0..=0x31FF | 0xFF66..=0xFF9F => Some(Script::Japanese),
        0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xF900..=0xFAFF => Some(Script::Chinese),
        0x0E00..=0x0E7F => Some(Script::Thai),
        _ => None,
    }
}

/// Arquivos candidatos em C:\Windows\Fonts, na ordem de preferência.
fn candidates(s: Script) -> &'static [&'static str] {
    match s {
        Script::Korean => &["malgun.ttf", "gulim.ttc"],
        Script::Japanese => &["YuGothR.ttc", "meiryo.ttc", "msgothic.ttc"],
        Script::Chinese => &["msjh.ttc", "msyh.ttc", "simsun.ttc"],
        Script::Thai => &["LeelawUI.ttf", "leelawad.ttf", "tahoma.ttf"],
    }
}

#[derive(Default)]
pub struct Fonts {
    loaded: HashSet<Script>,
    checked: HashSet<String>,
}

impl Fonts {
    /// Garante que `text` possa ser desenhado. Barato para nomes já vistos.
    pub fn ensure(&mut self, ctx: &egui::Context, text: &str) {
        if self.checked.contains(text) {
            return;
        }
        self.checked.insert(text.to_string());
        let needed: HashSet<Script> = text.chars().filter_map(script_of).collect();
        let fonts_dir = std::env::var_os("WINDIR")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| "C:\\Windows".into())
            .join("Fonts");
        for s in needed {
            if !self.loaded.insert(s) {
                continue;
            }
            let Some(bytes) = candidates(s)
                .iter()
                .find_map(|f| std::fs::read(fonts_dir.join(f)).ok())
            else {
                continue;
            };
            ctx.add_font(FontInsert::new(
                &format!("system-{s:?}"),
                FontData::from_owned(bytes),
                vec![InsertFontFamily {
                    family: FontFamily::Proportional,
                    priority: FontPriority::Lowest,
                }],
            ));
            ctx.request_repaint();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_scripts() {
        assert_eq!(script_of('한'), Some(Script::Korean));
        assert_eq!(script_of('の'), Some(Script::Japanese));
        assert_eq!(script_of('龍'), Some(Script::Chinese));
        assert_eq!(script_of('ก'), Some(Script::Thai));
        assert_eq!(script_of('é'), None);
    }
}
