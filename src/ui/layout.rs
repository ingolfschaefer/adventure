use crate::app::{SCREEN_H, SCREEN_W, STAGE_H};
use crate::gfx::Rect;

/// Screen areas of the game window: stage, sentence line, verbs, inventory and portraits.
#[derive(Clone, Debug)]
pub struct GameLayout {
    pub stage: Rect,
    /// Everything below the stage.
    pub panel: Rect,
    pub sentence: Rect,
    /// Verb button rectangles, row-major (3×3 by default).
    pub verbs: Vec<Rect>,
    pub verb_cols: usize,
    pub inventory: Rect,
    pub inv_slots: Vec<Rect>,
    pub inv_cols: usize,
    pub inv_up: Rect,
    pub inv_down: Rect,
    pub portraits: Vec<Rect>,
    /// Area used by dialog choices (replaces sentence line, verbs and inventory).
    pub dialog: Rect,
}

impl Default for GameLayout {
    fn default() -> Self {
        GameLayout::standard(3, 3, 3)
    }
}

impl GameLayout {
    pub fn standard(verb_cols: usize, verb_rows: usize, party: usize) -> GameLayout {
        let stage = Rect::new(0, 0, SCREEN_W, STAGE_H);
        let panel = Rect::new(0, STAGE_H, SCREEN_W, SCREEN_H - STAGE_H);
        let sentence = Rect::new(0, STAGE_H, SCREEN_W, 12);
        let mut verbs = Vec::new();
        let vw = 150 / verb_cols.max(1) as i32;
        let vh = 66 / verb_rows.max(1) as i32;
        for r in 0..verb_rows {
            for c in 0..verb_cols {
                verbs.push(Rect::new(c as i32 * vw, 173 + r as i32 * vh, vw, vh));
            }
        }
        let inventory = Rect::new(152, 174, 128, 64);
        let mut inv_slots = Vec::new();
        for r in 0..2 {
            for c in 0..4 {
                inv_slots.push(Rect::new(152 + c * 32, 174 + r * 32, 31, 31));
            }
        }
        let inv_up = Rect::new(281, 174, 12, 31);
        let inv_down = Rect::new(281, 206, 12, 31);
        let portraits = (0..party.min(3)).map(|i| Rect::new(294, 174 + i as i32 * 22, 26, 21)).collect();
        GameLayout {
            stage,
            panel,
            sentence,
            verbs,
            verb_cols,
            inventory,
            inv_slots,
            inv_cols: 4,
            inv_up,
            inv_down,
            portraits,
            dialog: Rect::new(0, STAGE_H + 1, SCREEN_W, SCREEN_H - STAGE_H - 1),
        }
    }
}
