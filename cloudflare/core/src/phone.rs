// Server-authoritative Telephone (drawing chain) mode.
use crate::content::*;
use crate::model::*;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum PhonePhase {
    Step,
    Reveal,
    Ended,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct PhoneGame {
    pub cfg: RoomConfig,
    pub order: Vec<u32>,
    pub rounds: u8,
    pub step: u8,
    pub total_steps: u8,
    pub phase: PhonePhase,
    /// chains[starter_index_in_order] = items in order.
    pub chains: Vec<Vec<PhoneItem>>,
    pub submitted: HashSet<u32>,
    pub drafts: HashMap<u32, Vec<Stroke>>,
    #[serde(default)]
    pub redo_drafts: HashMap<u32, Vec<Stroke>>,
    pub suggestions: HashMap<u32, String>,
    pub step_ms: i64,
    pub phase_seq: u32,
    pub reveal_index: usize,
}

impl PhoneGame {
    pub fn new(cfg: &RoomConfig, ids: &[u32], rng: &mut Rng) -> PhoneGame {
        let mut order = ids.to_vec();
        rng.shuffle(&mut order);
        let rounds = cfg.phone_rounds.clamp(1, 4);
        let n = order.len();
        let mut g = PhoneGame {
            cfg: cfg.clone(),
            chains: vec![Vec::new(); n],
            order,
            rounds,
            step: 0,
            total_steps: 1 + 2 * rounds,
            phase: PhonePhase::Step,
            submitted: HashSet::new(),
            drafts: HashMap::new(),
            redo_drafts: HashMap::new(),
            suggestions: HashMap::new(),
            step_ms: 1000,
            phase_seq: 0,
            reveal_index: 0,
        };
        g.begin_step(rng);
        g
    }

    pub fn step_kind(&self, step: u8) -> &'static str {
        if step == 0 {
            "prompt"
        } else if step % 2 == 1 {
            "draw"
        } else {
            "describe"
        }
    }

    pub fn current_kind(&self) -> &'static str {
        self.step_kind(self.step)
    }

    /// Which chain index is player `actor` working on at `step`?
    fn chain_index_for(&self, actor: u32, step: u8) -> Option<usize> {
        let n = self.order.len();
        if n == 0 {
            return None;
        }
        let i = self.order.iter().position(|x| *x == actor)?;
        Some((i + n - (step as usize % n)) % n)
    }

    /// Which player contributes to chain `c` at `step`?
    pub fn contributor_for(&self, chain: usize, step: u8) -> Option<u32> {
        let n = self.order.len();
        if n == 0 {
            return None;
        }
        Some(self.order[(chain + step as usize) % n])
    }

    fn step_duration(&self, rng: &mut Rng) -> i64 {
        match self.step_kind(self.step) {
            "prompt" => {
                let _ = rng;
                self.cfg.phone_prompt_secs as i64 * 1000
            }
            "draw" => self.cfg.phone_draw_secs as i64 * 1000,
            _ => self.cfg.phone_describe_secs as i64 * 1000,
        }
    }

    pub fn begin_step(&mut self, rng: &mut Rng) {
        self.phase = PhonePhase::Step;
        self.submitted.clear();
        self.drafts.clear();
        self.redo_drafts.clear();
        self.suggestions.clear();
        self.phase_seq += 1;
        let kind = self.step_kind(self.step);
        if kind == "prompt" {
            for p in &self.order {
                let idx = rng.below(PHONE_PROMPTS.len());
                self.suggestions.insert(*p, PHONE_PROMPTS[idx].to_string());
            }
        }
        self.step_ms = self.step_duration(rng);
    }

    /// Store/overwrite a text submission (prompt or describe). Returns a human error message.
    pub fn submit_text(&mut self, actor: u32, raw: &str, names: &HashMap<u32, String>) -> Result<(), String> {
        if self.phase != PhonePhase::Step {
            return Err("Submissions are closed.".into());
        }
        let kind = self.current_kind();
        if kind == "draw" {
            return Err("This step expects a drawing, not text.".into());
        }
        let text: String = raw.trim().chars().take(140).collect();
        if text.is_empty() {
            return Err("Please write something first.".into());
        }
        let Some(c) = self.chain_index_for(actor, self.step) else {
            return Err("You are not part of this game.".into());
        };
        let item = PhoneItem { author: actor, kind: kind.to_string(), text, strokes: Vec::new() };
        // Overwrite the item for this step if the player already submitted.
        if let Some(pos) = self.chains[c].iter().position(|it| it.author == actor && it.kind == kind) {
            self.chains[c][pos] = item;
        } else {
            self.chains[c].push(item);
        }
        self.submitted.insert(actor);
        let _ = names;
        Ok(())
    }

    pub fn add_stroke(&mut self, actor: u32, stroke: Stroke) -> Result<(), String> {
        if self.phase != PhonePhase::Step || self.current_kind() != "draw" {
            return Err("Drawing is not open right now.".into());
        }
        if self.chain_index_for(actor, self.step).is_none() {
            return Err("You are not part of this game.".into());
        }
        if self.submitted.contains(&actor) {
            return Err("You already finished your drawing.".into());
        }
        let draft = self.drafts.entry(actor).or_default();
        if draft.len() >= 400 {
            return Err("The canvas is full.".into());
        }
        let Some(s) = clean_stroke(stroke, 80) else {
            return Err("Empty stroke.".into());
        };
        draft.push(s);
        self.redo_drafts.remove(&actor);
        Ok(())
    }

    pub fn undo_stroke(&mut self, actor: u32) -> Result<(), String> {
        if self.phase != PhonePhase::Step || self.current_kind() != "draw" {
            return Err("Drawing is not open right now.".into());
        }
        if self.submitted.contains(&actor) {
            return Err("You already finished your drawing.".into());
        }
        if let Some(d) = self.drafts.get_mut(&actor) {
            if let Some(s) = d.pop() {
                self.redo_drafts.entry(actor).or_default().push(s);
            }
        }
        Ok(())
    }

    pub fn redo_stroke(&mut self, actor: u32) -> Result<(), String> {
        if self.phase != PhonePhase::Step || self.current_kind() != "draw" {
            return Err("Drawing is not open right now.".into());
        }
        if self.submitted.contains(&actor) {
            return Err("You already finished your drawing.".into());
        }
        if let Some(r) = self.redo_drafts.get_mut(&actor) {
            if let Some(s) = r.pop() {
                let draft = self.drafts.entry(actor).or_default();
                if draft.len() < 400 {
                    draft.push(s);
                }
            }
        }
        Ok(())
    }

    pub fn clear_strokes(&mut self, actor: u32) -> Result<(), String> {
        if self.phase != PhonePhase::Step || self.current_kind() != "draw" {
            return Err("Drawing is not open right now.".into());
        }
        if self.submitted.contains(&actor) {
            return Err("You already finished your drawing.".into());
        }
        if let Some(d) = self.drafts.get_mut(&actor) {
            d.clear();
        }
        self.redo_drafts.remove(&actor);
        Ok(())
    }

    /// Finish the drawing step for `actor` (their draft becomes the submission).
    pub fn submit_drawing(&mut self, actor: u32) -> Result<(), String> {
        if self.phase != PhonePhase::Step || self.current_kind() != "draw" {
            return Err("Drawing is not open right now.".into());
        }
        let Some(c) = self.chain_index_for(actor, self.step) else {
            return Err("You are not part of this game.".into());
        };
        if self.submitted.contains(&actor) {
            return Ok(());
        }
        let strokes = self.drafts.get(&actor).cloned().unwrap_or_default();
        self.chains[c].push(PhoneItem { author: actor, kind: "draw".into(), text: String::new(), strokes });
        self.submitted.insert(actor);
        Ok(())
    }

    /// Replace a submitted drawing (used by the room after a bot streams strokes in).
    pub fn force_drawing(&mut self, actor: u32, strokes: Vec<Stroke>, names: &HashMap<u32, String>) {
        if self.phase != PhonePhase::Step || self.current_kind() != "draw" {
            return;
        }
        let Some(c) = self.chain_index_for(actor, self.step) else { return };
        let item = PhoneItem { author: actor, kind: "draw".into(), text: String::new(), strokes };
        if let Some(pos) = self.chains[c].iter().position(|it| it.author == actor && it.kind == "draw") {
            self.chains[c][pos] = item;
        } else {
            self.chains[c].push(item);
        }
        self.submitted.insert(actor);
        let _ = names;
    }

    pub fn all_submitted(&self) -> bool {
        self.order.iter().all(|id| self.submitted.contains(id))
    }

    /// Fill in anything missing and advance. `bot_text` supplies bot-flavoured fallbacks.
    pub fn finish_step(&mut self, rng: &mut Rng, names: &HashMap<u32, String>, is_bot: &dyn Fn(u32) -> bool) {
        if self.phase != PhonePhase::Step {
            return;
        }
        let kind = self.current_kind();
        let n = self.order.len();
        let mut used: HashSet<String> = HashSet::new();
        for chain in self.chains.iter() {
            for it in chain {
                if !it.text.is_empty() {
                    used.insert(it.text.clone());
                }
            }
        }
        for c in 0..n {
            let Some(actor) = self.contributor_for(c, self.step) else { continue };
            if self.submitted.contains(&actor) {
                continue;
            }
            let item = match kind {
                "prompt" => {
                    // Pick an unused prompt.
                    let mut pick = PHONE_PROMPTS[rng.below(PHONE_PROMPTS.len())].to_string();
                    for _ in 0..12 {
                        if !used.contains(&pick) {
                            break;
                        }
                        pick = PHONE_PROMPTS[rng.below(PHONE_PROMPTS.len())].to_string();
                    }
                    used.insert(pick.clone());
                    PhoneItem { author: actor, kind: "prompt".into(), text: pick, strokes: Vec::new() }
                }
                "draw" => {
                    let strokes = if is_bot(actor) {
                        let count = 5 + rng.below(3);
                        random_drawing(rng, count)
                    } else {
                        Vec::new()
                    };
                    PhoneItem { author: actor, kind: "draw".into(), text: String::new(), strokes }
                }
                _ => {
                    let text = if is_bot(actor) {
                        BOT_DRAW_DESCRIPTIONS[rng.below(BOT_DRAW_DESCRIPTIONS.len())].to_string()
                    } else {
                        "(said nothing)".to_string()
                    };
                    PhoneItem { author: actor, kind: "describe".into(), text, strokes: Vec::new() }
                }
            };
            self.chains[c].push(item);
        }
        let _ = names;
        if (self.step + 1) as usize >= self.total_steps as usize {
            self.phase = PhonePhase::Reveal;
            self.reveal_index = 0;
            self.phase_ms_zero();
            self.phase_seq += 1;
        } else {
            self.step += 1;
            self.begin_step(rng);
        }
    }

    fn phase_ms_zero(&mut self) {
        self.step_ms = 0;
    }

    pub fn reveal_step(&mut self, delta: i32) -> Result<(), String> {
        if self.phase != PhonePhase::Reveal {
            return Err("The reveal is not active.".into());
        }
        let max = self.order.len().saturating_sub(1) as i32;
        let ni = (self.reveal_index as i32 + delta).clamp(0, max.max(0));
        self.reveal_index = ni as usize;
        self.phase_seq += 1;
        Ok(())
    }

    pub fn reveal_finish(&mut self) -> Result<(), String> {
        if self.phase != PhonePhase::Reveal {
            return Err("The reveal is not active.".into());
        }
        self.phase = PhonePhase::Ended;
        self.phase_seq += 1;
        Ok(())
    }

    /// What the viewer received from the previous step, if anything.
    pub fn incoming_for(&self, viewer: u32) -> Option<&PhoneItem> {
        if self.step == 0 || self.phase != PhonePhase::Step {
            return None;
        }
        let c = self.chain_index_for(viewer, self.step)?;
        self.chains.get(c)?.get(self.step as usize - 1)
    }

    pub fn your_submission_text(&self, viewer: u32) -> Option<String> {
        if self.phase != PhonePhase::Step {
            return None;
        }
        let kind = self.current_kind();
        if kind == "draw" {
            return None;
        }
        let c = self.chain_index_for(viewer, self.step)?;
        self.chains.get(c)?.iter().rev().find(|it| it.author == viewer && it.kind == kind).map(|it| it.text.clone())
    }

    fn build_chains(&self) -> Vec<PhoneChain> {
        self.order
            .iter()
            .enumerate()
            .map(|(i, starter)| PhoneChain { starter: *starter, items: self.chains.get(i).cloned().unwrap_or_default() })
            .collect()
    }

    #[allow(clippy::too_many_arguments)]
    pub fn make_view(
        &self,
        viewer: u32,
        remaining_ms: i64,
        paused: Option<String>,
        online: &HashSet<u32>,
    ) -> PhoneView {
        let mut v = PhoneView::default();
        v.cycle = if self.step == 0 { 1 } else { ((self.step + 1) / 2).max(1) };
        v.rounds = self.rounds;
        v.step = self.step;
        v.total_steps = self.total_steps;
        v.remaining_ms = remaining_ms.max(0);
        v.step_ms = self.step_ms.max(1);
        v.paused = paused.clone();
        v.phase_seq = self.phase_seq;
        v.submitted = self.order.iter().cloned().filter(|id| self.submitted.contains(id)).collect();
        v.you_submitted = self.submitted.contains(&viewer);
        let active = paused.is_none() && online.contains(&viewer);
        let _ = active;
        match self.phase {
            PhonePhase::Step => {
                v.phase = self.current_kind().to_string();
                v.prompt_text = self.suggestions.get(&viewer).cloned();
                if let Some(prev) = self.incoming_for(viewer) {
                    if self.current_kind() == "draw" {
                        v.prompt_text = Some(prev.text.clone());
                    } else if self.current_kind() == "describe" {
                        v.received_drawing = Some(prev.strokes.clone());
                    }
                }
                v.your_submission_text = self.your_submission_text(viewer);
                if self.current_kind() == "draw" && !v.you_submitted {
                    v.received_drawing = self.drafts.get(&viewer).cloned();
                }
            }
            PhonePhase::Reveal | PhonePhase::Ended => {
                v.phase = if self.phase == PhonePhase::Reveal { "reveal".into() } else { "ended".into() };
                v.reveal_index = self.reveal_index;
                v.chains = self.build_chains();
            }
        }
        v
    }
}

/// Sanitize an incoming stroke from a client (shared by Draw & Phone).
pub fn clean_stroke(mut s: Stroke, max_pts: usize) -> Option<Stroke> {
    if s.pts.is_empty() {
        return None;
    }
    if s.pts.len() > max_pts {
        let step = s.pts.len() as f32 / max_pts as f32;
        let mut out = Vec::with_capacity(max_pts);
        let mut i = 0.0f32;
        while (i as usize) < s.pts.len() && out.len() < max_pts {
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
    s.sz = s.sz.clamp(1, 2);
    if let Some(h) = &mut s.hex {
        let trimmed: String = h.trim().chars().filter(|c| !c.is_control()).take(16).collect();
        if trimmed.is_empty() {
            s.hex = None;
        } else {
            *h = trimmed;
        }
    }
    Some(s)
}
