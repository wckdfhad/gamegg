// Server-authoritative Draw & Guess mode.
use crate::content::*;
use crate::model::*;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum DrawPhase {
    Choosing,
    Drawing,
    RoundEnd,
    Ended,
}

impl DrawPhase {
    pub fn as_str(&self) -> &'static str {
        match self {
            DrawPhase::Choosing => "choosing",
            DrawPhase::Drawing => "drawing",
            DrawPhase::RoundEnd => "round_end",
            DrawPhase::Ended => "ended",
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct StrokeRec {
    pub owner: u32,
    pub stroke: Stroke,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct DrawGame {
    pub cfg: RoomConfig,
    pub phase: DrawPhase,
    pub round: u8,
    pub total_rounds: u8,
    pub order: Vec<u32>,
    pub turn_index: usize,
    pub global_turn: u16,
    pub total_turns: u16,
    pub drawer: u32,
    pub word: String,
    pub choices: Vec<String>,
    pub reveal_order: Vec<usize>,
    pub strokes: Vec<StrokeRec>,
    #[serde(default)]
    pub redo_stack: Vec<StrokeRec>,
    pub stroke_seq: u64,
    pub chat: Vec<ChatMsg>,
    pub scores: HashMap<u32, u32>,
    pub round_gains: HashMap<u32, i32>,
    pub guessed: Vec<u32>,
    pub phase_ms: i64,
    pub last_word: Option<String>,
    pub phase_seq: u32,
    pub used_words: Vec<String>,
    pub turn_counted: bool,
}

pub const CHOOSE_MS: i64 = 15_000;
pub const ROUND_END_MS: i64 = 5_000;

fn drawable_words() -> Vec<&'static str> {
    let mut v: Vec<&'static str> = DRAW_WORDS.to_vec();
    v.sort();
    v.dedup();
    v
}

impl DrawGame {
    pub fn new(cfg: &RoomConfig, ids: &[u32], rng: &mut Rng) -> DrawGame {
        let mut order = ids.to_vec();
        rng.shuffle(&mut order);
        let total_rounds = cfg.draw_rounds.clamp(1, 8);
        let n = order.len().max(1) as u16;
        let mut g = DrawGame {
            cfg: cfg.clone(),
            phase: DrawPhase::Choosing,
            round: 0,
            total_rounds,
            order,
            turn_index: 0,
            global_turn: 0,
            total_turns: total_rounds as u16 * n,
            drawer: 0,
            word: String::new(),
            choices: Vec::new(),
            reveal_order: Vec::new(),
            strokes: Vec::new(),
            redo_stack: Vec::new(),
            stroke_seq: 1,
            chat: Vec::new(),
            scores: HashMap::new(),
            round_gains: HashMap::new(),
            guessed: Vec::new(),
            phase_ms: CHOOSE_MS,
            last_word: None,
            phase_seq: 0,
            used_words: Vec::new(),
            turn_counted: false,
        };
        for id in &g.order {
            g.scores.insert(*id, 0);
        }
        g.round = 1;
        g.begin_turn(rng);
        g
    }

    pub fn begin_turn(&mut self, rng: &mut Rng) {
        self.phase = DrawPhase::Choosing;
        self.drawer = self.order[self.turn_index];
        self.word.clear();
        self.reveal_order.clear();
        self.strokes.clear();
        self.redo_stack.clear();
        self.stroke_seq += 1;
        self.guessed.clear();
        self.round_gains.clear();
        self.chat.clear();
        self.phase_ms = CHOOSE_MS;
        self.phase_seq += 1;
        self.turn_counted = false;
        // Pick 3 distinct words, preferring ones not used recently.
        let words = drawable_words();
        let mut pool: Vec<&'static str> = words.iter().cloned().filter(|w| !self.used_words.contains(&w.to_string())).collect();
        if pool.len() < 3 {
            self.used_words.clear();
            pool = words.clone();
        }
        rng.shuffle(&mut pool);
        self.choices = pool.into_iter().take(3).map(|s| s.to_string()).collect();
    }

    pub fn choose(&mut self, actor: u32, index: u8, rng: &mut Rng, names: &HashMap<u32, String>) -> Result<(), String> {
        if self.phase != DrawPhase::Choosing {
            return Err("It is not time to choose a word.".into());
        }
        if actor != self.drawer {
            return Err("Only the drawer chooses the word.".into());
        }
        let idx = index as usize;
        if idx >= self.choices.len() {
            return Err("Invalid word choice.".into());
        }
        self.word = self.choices[idx].clone();
        self.used_words.push(self.word.clone());
        // Letters to reveal over time (non-space positions, shuffled).
        let mut letters: Vec<usize> = self.word.chars().enumerate().filter(|(_, c)| c.is_alphanumeric()).map(|(i, _)| i).collect();
        rng.shuffle(&mut letters);
        let letter_count = letters.len();
        let reveal_count = if letter_count <= 3 { 0 } else { (letter_count / 2).max(1) };
        letters.truncate(reveal_count);
        self.reveal_order = letters;
        self.phase = DrawPhase::Drawing;
        self.phase_ms = self.cfg.draw_secs as i64 * 1000;
        self.phase_seq += 1;
        let dname = names.get(&self.drawer).cloned().unwrap_or_else(|| "Someone".into());
        self.chat.push(ChatMsg::system(format!("{} is drawing — start guessing!", dname), "public"));
        Ok(())
    }

    pub fn auto_choose(&mut self, rng: &mut Rng, names: &HashMap<u32, String>) {
        if self.phase == DrawPhase::Choosing {
            let _ = self.choose(self.drawer, 0, rng, names);
        }
    }

    pub fn add_stroke(&mut self, actor: u32, stroke: Stroke) -> Result<(), String> {
        if self.phase != DrawPhase::Drawing {
            return Err("Drawing is not open right now.".into());
        }
        if actor != self.drawer {
            return Err("Only the drawer can draw.".into());
        }
        if self.strokes.len() >= 700 {
            return Err("The canvas is full.".into());
        }
        let mut s = stroke;
        if s.pts.is_empty() {
            return Err("Empty stroke.".into());
        }
        if s.pts.len() > 80 {
            let step = s.pts.len() as f32 / 80.0;
            let mut out = Vec::with_capacity(80);
            let mut i = 0.0f32;
            while (i as usize) < s.pts.len() && out.len() < 80 {
                out.push(s.pts[i as usize]);
                i += step;
            }
            s.pts = out;
        }
        for p in s.pts.iter_mut() {
            p[0] = p[0].clamp(-0.02, 1.02);
            p[1] = p[1].clamp(-0.02, 1.02);
        }
        s.c = s.c.min(31);
        s.sz = s.sz.min(2);
        if let Some(h) = &mut s.hex {
            let trimmed: String = h.trim().chars().filter(|c| !c.is_control()).take(16).collect();
            if trimmed.is_empty() {
                s.hex = None;
            } else {
                *h = trimmed;
            }
        }
        self.strokes.push(StrokeRec { owner: actor, stroke: s });
        self.redo_stack.clear();
        self.stroke_seq += 1;
        Ok(())
    }

    pub fn undo(&mut self, actor: u32) -> Result<(), String> {
        if self.phase != DrawPhase::Drawing || actor != self.drawer {
            return Err("Only the drawer can undo.".into());
        }
        if let Some(pos) = self.strokes.iter().rposition(|s| s.owner == actor) {
            let rec = self.strokes.remove(pos);
            self.redo_stack.push(rec);
            self.stroke_seq += 1;
        }
        Ok(())
    }

    pub fn redo(&mut self, actor: u32) -> Result<(), String> {
        if self.phase != DrawPhase::Drawing || actor != self.drawer {
            return Err("Only the drawer can redo.".into());
        }
        if let Some(pos) = self.redo_stack.iter().rposition(|s| s.owner == actor) {
            if self.strokes.len() >= 700 {
                return Err("The canvas is full.".into());
            }
            let rec = self.redo_stack.remove(pos);
            self.strokes.push(rec);
            self.stroke_seq += 1;
        }
        Ok(())
    }

    pub fn clear(&mut self, actor: u32) -> Result<(), String> {
        if self.phase != DrawPhase::Drawing || actor != self.drawer {
            return Err("Only the drawer can clear the canvas.".into());
        }
        if !self.strokes.is_empty() || !self.redo_stack.is_empty() {
            self.strokes.clear();
            self.redo_stack.clear();
            self.stroke_seq += 1;
        }
        Ok(())
    }

    /// Process a chat message. During Drawing, non-drawer messages are guesses.
    pub fn handle_chat(&mut self, actor: u32, name: &str, text: &str, names: &HashMap<u32, String>, rng: &mut Rng) {
        let text = text.trim().to_string();
        if text.is_empty() {
            return;
        }
        if self.phase != DrawPhase::Drawing {
            let m = ChatMsg::chat(actor, name, text, "public");
            self.chat.push(m);
            self.trim_chat();
            return;
        }
        if actor == self.drawer {
            self.chat.push(ChatMsg::chat(actor, name, text, "public"));
            self.trim_chat();
            return;
        }
        if self.guessed.contains(&actor) {
            // Guessed players chat among themselves and the drawer.
            let mut m = ChatMsg::chat(actor, name, text, "public");
            m.kind = "guessed_chat".into();
            self.chat.push(m);
            self.trim_chat();
            return;
        }
        if self.word.is_empty() {
            return;
        }
        if normalize_guess(&text) == normalize_guess(&self.word) {
            self.accept_guess(actor, name, names);
        } else {
            let close = is_close_guess(&text, &self.word);
            let mut m = ChatMsg::chat(actor, name, text, "public");
            if close {
                m.kind = "close".into();
            }
            self.chat.push(m);
            self.trim_chat();
        }
        let _ = rng;
    }

    pub fn accept_guess(&mut self, actor: u32, name: &str, names: &HashMap<u32, String>) {
        if self.guessed.contains(&actor) {
            return;
        }
        // Points: guesser 40..100 depending on time left, plus a podium bonus; drawer 20 per guesser.
        let frac = 1.0; // time fraction is added by the room through accept_guess_at
        let _ = frac;
        self.accept_guess_at(actor, name, names, 1.0);
    }

    pub fn accept_guess_at(&mut self, actor: u32, name: &str, names: &HashMap<u32, String>, time_left_frac: f32) {
        if self.guessed.contains(&actor) {
            return;
        }
        let frac = time_left_frac.clamp(0.0, 1.0);
        let order_bonus = match self.guessed.len() {
            0 => 20,
            1 => 10,
            _ => 0,
        };
        let pts = 40 + (60.0 * frac).round() as i32 + order_bonus;
        *self.scores.entry(actor).or_insert(0) = self.scores.get(&actor).copied().unwrap_or(0).saturating_add(pts.max(0) as u32);
        *self.round_gains.entry(actor).or_insert(0) += pts;
        *self.round_gains.entry(self.drawer).or_insert(0) += 20;
        *self.scores.entry(self.drawer).or_insert(0) = self.scores.get(&self.drawer).copied().unwrap_or(0).saturating_add(20);
        self.guessed.push(actor);
        self.chat.push(ChatMsg::special(Some(actor), name, format!("{} guessed the word! +{}", name, pts), "correct", "public"));
        let eligible: Vec<u32> = self.order.iter().cloned().filter(|id| *id != self.drawer).collect();
        if eligible.iter().all(|id| self.guessed.contains(id)) {
            // Everyone guessed: reward the drawer a small bonus and reveal the word.
            *self.round_gains.entry(self.drawer).or_insert(0) += 10;
            *self.scores.entry(self.drawer).or_insert(0) = self.scores.get(&self.drawer).copied().unwrap_or(0).saturating_add(10);
            let _ = names;
            self.finish_drawing(names, true);
        }
    }

    fn trim_chat(&mut self) {
        if self.chat.len() > 120 {
            let extra = self.chat.len() - 120;
            self.chat.drain(0..extra);
        }
    }

    /// End the drawing timer (or all guessed): reveal the word and show RoundEnd.
    pub fn finish_drawing(&mut self, names: &HashMap<u32, String>, all_guessed: bool) {
        if self.phase != DrawPhase::Drawing {
            return;
        }
        self.phase = DrawPhase::RoundEnd;
        self.phase_ms = ROUND_END_MS;
        self.phase_seq += 1;
        self.last_word = Some(self.word.clone());
        let dname = names.get(&self.drawer).cloned().unwrap_or_else(|| "Someone".into());
        let msg = if all_guessed {
            format!("Everyone guessed it! The word was \"{}\".", self.word)
        } else {
            format!("Time is up! The word was \"{}\".", self.word)
        };
        let _ = dname;
        self.chat.push(ChatMsg::special(None, "", msg, "reveal", "public"));
        self.trim_chat();
    }

    /// Advance after RoundEnd. Returns true if the game ended.
    pub fn next_turn(&mut self, rng: &mut Rng, names: &HashMap<u32, String>) -> bool {
        self.turn_index += 1;
        self.global_turn += 1;
        if self.turn_index >= self.order.len() {
            self.turn_index = 0;
            self.round += 1;
            rng.shuffle(&mut self.order);
        }
        if self.round > self.total_rounds {
            self.phase = DrawPhase::Ended;
            self.phase_ms = 0;
            self.phase_seq += 1;
            self.choices.clear();
            let mut sorted: Vec<(u32, u32)> = self.scores.iter().map(|(k, v)| (*k, *v)).collect();
            sorted.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
            if let Some((w, s)) = sorted.first() {
                let wname = names.get(w).cloned().unwrap_or_default();
                // Avoid referencing `self` immutably inside the push
                let _ = (wname, s);
            }
            return true;
        }
        self.begin_turn(rng);
        false
    }

    pub fn hint_at(&self, phase: DrawPhase, remaining_ms: i64, phase_ms: i64) -> (String, usize) {
        let len = self.word.chars().count();
        if self.word.is_empty() {
            return (String::new(), 0);
        }
        if phase != DrawPhase::Drawing {
            return (self.word.to_uppercase(), len);
        }
        let total = phase_ms.max(1) as f32;
        let elapsed_frac = (1.0 - (remaining_ms.max(0) as f32 / total)).clamp(0.0, 1.0);
        let n_rev = self.reveal_order.len();
        let mut revealed = 0usize;
        for k in 0..n_rev {
            // Reveal letter k at fraction (k+1)/(n_rev+1) * 0.85
            let at = ((k + 1) as f32 / (n_rev + 1) as f32) * 0.85;
            if elapsed_frac >= at {
                revealed += 1;
            }
        }
        let mut mask: Vec<bool> = vec![false; len];
        for i in 0..revealed.min(self.reveal_order.len()) {
            if let Some(pos) = self.reveal_order.get(i) {
                if *pos < mask.len() {
                    mask[*pos] = true;
                }
            }
        }
        (mask_word(&self.word, &mask), len)
    }

    pub fn make_view(
        &self,
        viewer: u32,
        cfg: &RoomConfig,
        online: &HashSet<u32>,
        remaining_ms: i64,
        paused: Option<String>,
        host: u32,
    ) -> DrawView {
        let mut v = DrawView::default();
        v.phase = self.phase.as_str().to_string();
        v.round = self.round.min(self.total_rounds.max(1));
        v.total_rounds = self.total_rounds;
        v.turn = (self.global_turn + 1).min(self.total_turns.max(1));
        v.total_turns = self.total_turns;
        v.drawer = if self.phase == DrawPhase::Ended { None } else { Some(self.drawer) };
        v.remaining_ms = remaining_ms.max(0);
        v.phase_ms = self.phase_ms;
        v.paused = paused.clone();
        v.phase_seq = self.phase_seq;
        v.you_are_drawer = self.drawer == viewer && self.phase != DrawPhase::Ended;
        let active = paused.is_none() && online.contains(&viewer);
        v.can_draw = v.you_are_drawer && self.phase == DrawPhase::Drawing && active;
        v.can_choose = v.you_are_drawer && self.phase == DrawPhase::Choosing && active;
        v.can_guess = !v.you_are_drawer && self.phase == DrawPhase::Drawing && active && !self.guessed.contains(&viewer);
        v.you_guessed = self.guessed.contains(&viewer);
        v.guessed = self.guessed.clone();
        let (hint, wlen) = if self.word.is_empty() {
            ("".to_string(), 0)
        } else {
            self.hint_at(self.phase, remaining_ms, self.phase_ms)
        };
        v.word_hint = hint;
        v.word_len = wlen as u32;
        let reveal_word = self.phase == DrawPhase::RoundEnd || self.phase == DrawPhase::Ended || v.you_are_drawer;
        v.word = if reveal_word && !self.word.is_empty() { Some(self.word.clone()) } else { None };
        if v.you_are_drawer && self.phase == DrawPhase::Choosing {
            v.choices = self.choices.clone();
        }
        // scores sorted desc
        let mut sc: Vec<(u32, u32)> = self.scores.iter().map(|(k, v)| (*k, *v)).collect();
        sc.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        v.scores = sc;
        let mut gains: Vec<(u32, i32)> = self.round_gains.iter().map(|(k, v)| (*k, *v)).collect();
        gains.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        v.round_gains = gains;
        v.strokes = self.strokes.iter().map(|s| s.stroke.clone()).collect();
        v.stroke_seq = self.stroke_seq;
        let viewer_can_see_guessed = viewer == self.drawer || self.guessed.contains(&viewer);
        v.chat = self
            .chat
            .iter()
            .filter(|m| viewer_can_see_guessed || m.kind != "guessed_chat")
            .cloned()
            .collect();
        let _ = (cfg, host);
        v
    }
}

/// Levenshtein distance <= 1 (for non-guessed players, used to flag "close" guesses).
pub fn is_close_guess(guess: &str, word: &str) -> bool {
    let g = normalize_guess(guess);
    let w = normalize_guess(word);
    if g.is_empty() || w.is_empty() || g == w {
        return false;
    }
    let gb: Vec<char> = g.chars().collect();
    let wb: Vec<char> = w.chars().collect();
    if (gb.len() as i32 - wb.len() as i32).abs() > 1 || gb.len() < 4 {
        return false;
    }
    if gb.is_empty() || wb.is_empty() {
        return false;
    }
    let (long, short) = if gb.len() >= wb.len() { (gb, wb) } else { (wb, gb) };
    let (mut i, mut j, mut diff) = (0usize, 0usize, 0usize);
    while i < long.len() && j < short.len() {
        if long[i] == short[j] {
            i += 1;
            j += 1;
        } else {
            diff += 1;
            if diff > 1 {
                return false;
            }
            if long.len() == short.len() {
                i += 1;
                j += 1;
            } else {
                i += 1;
            }
        }
    }
    if i < long.len() {
        diff += 1;
    }
    diff <= 1
}
