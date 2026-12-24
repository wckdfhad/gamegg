// Content lists and a tiny deterministic RNG (no external crates).
use crate::model::Stroke;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Rng(pub u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed ^ 0x9E3779B97F4A7C15 | 1)
    }
    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545F4914F6CDD1D)
    }
    pub fn below(&mut self, n: usize) -> usize {
        if n == 0 {
            return 0;
        }
        (self.next_u64() % n as u64) as usize
    }
    pub fn range(&mut self, lo: i64, hi: i64) -> i64 {
        if hi <= lo {
            return lo;
        }
        lo + (self.next_u64() % ((hi - lo + 1) as u64)) as i64
    }
    pub fn chance(&mut self, p: f32) -> bool {
        ((self.next_u64() >> 11) as f64 / (1u64 << 53) as f64) < p as f64
    }
    pub fn shuffle<T>(&mut self, v: &mut [T]) {
        let n = v.len();
        for i in (1..n).rev() {
            let j = self.below(i + 1);
            v.swap(i, j);
        }
    }
    pub fn pick<'a, T>(&mut self, v: &'a [T]) -> &'a T {
        &v[self.below(v.len())]
    }
}

pub fn random_code(rng: &mut Rng) -> String {
    // No ambiguous characters (0/O, 1/I/L).
    const CH: &[u8] = b"ABCDEFGHJKMNPQRSTUVWXYZ23456789";
    let mut s = String::new();
    for _ in 0..5 {
        s.push(CH[rng.below(CH.len())] as char);
    }
    s
}

pub fn random_token(rng: &mut Rng) -> String {
    let mut s = String::new();
    for _ in 0..32 {
        s.push(std::char::from_digit((rng.next_u64() & 15) as u32, 16).unwrap());
    }
    s
}

pub const BOT_NAMES: [&str; 24] = [
    "Nova", "Pip", "Milo", "Sage", "Juno", "Rex", "Luna", "Finn", "Cleo", "Dax", "Ivy", "Moss", "Poppy", "Ziggy", "Echo", "Fern", "Bolt", "Wren", "Toby", "Hazel", "Ollie", "Suki", "Bean", "Rory",
];

pub const DRAW_WORDS: [&str; 252] = [
    "apple", "banana", "guitar", "rocket", "castle", "dragon", "pizza", "snowman", "umbrella", "elephant", "bicycle", "lighthouse", "sandwich", "volcano", "octopus", "cactus",
    "balloon", "penguin", "treasure", "rainbow", "pancake", "dinosaur", "spaceship", "cupcake", "waterfall", "sunflower", "keyboard", "hamburger", "telescope", "pineapple", "firetruck", "jellyfish",
    "mountain", "butterfly", "chocolate", "astronaut", "campfire", "dolphin", "hedgehog", "kangaroo", "lollipop", "mermaid", "mushroom", "popcorn", "sailboat", "skeleton", "spider", "strawberry",
    "sunshine", "tornado", "wizard", "airplane", "anchor", "backpack", "bathtub", "beach", "beetle", "birthday", "blanket", "blender", "bridge", "broom", "bubble", "bucket",
    "candle", "carpet", "carrot", "cheese", "cherry", "chicken", "cloud", "clown", "compass", "cookie", "crab", "crown", "desert", "diamond", "donut", "door",
    "drum", "duck", "eagle", "Earth", "eggplant", "envelope", "factory", "fairy", "fan", "feather", "fence", "fish", "flamingo", "flower", "football", "forest",
    "fox", "frog", "garden", "ghost", "giraffe", "glasses", "globe", "gorilla", "harp", "heart", "helicopter", "hippo", "horse", "hotdog", "house", "igloo",
    "island", "jacket", "jelly", "kettle", "key", "kite", "koala", "ladder", "ladybug", "lamp", "lemon", "leopard", "library", "lion", "lizard", "lobster",
    "magnet", "mailbox", "monkey", "moon", "motorcycle", "paintbrush", "palm", "parrot", "peach", "peacock", "pear", "pencil",
    "acorn", "alligator", "ambulance", "ant", "aquarium", "avocado", "axe", "bagel", "bakery", "bamboo", "banjo", "barn", "baseball", "basket", "basketball", "bat",
    "bear", "beaver", "bed", "bee", "bell", "bench", "binoculars", "birdhouse", "biscuit", "blimp", "boat", "bone", "book", "boomerang", "boot", "bottle",
    "bow", "bowling", "broccoli", "bulldozer", "bunkbed", "bus", "butter", "cabin", "cage", "cake", "calculator", "camel", "camera", "canoe", "canyon", "cape",
    "caravan", "carousel", "catapult", "caterpillar", "cauldron", "cave", "cello", "chameleon", "cheetah", "chess", "chimney", "chopsticks", "clarinet", "cliff", "clock", "coconut",
    "coffee", "coin", "comet", "corn", "couch", "cow", "crane", "croissant", "crocodile", "crossbow", "crystal", "curtain", "daisy", "deer", "desk", "dice",
    "doghouse", "dome", "donkey", "doormat", "dove", "drawer", "dress", "dumbbell", "earmuffs", "easel", "eclipse", "egg", "elevator", "emerald", "escalator", "eyepatch",
    "ferriswheel", "fiddle", "fireplace", "flashlight", "flute", "fountain", "fridge", "fryingpan", "funnel", "galaxy", "garage", "garlic", "geyser", "gift", "gingerbread", "glacier",
];

pub const PHONE_PROMPTS: [&str; 44] = [
    "A cat riding a skateboard through the city",
    "My grandma winning a dance battle",
    "A penguin in a tuxedo ordering coffee",
    "The worst birthday party ever",
    "A dragon who is afraid of heights",
    "Two robots falling in love at a bus stop",
    "A dog driving a taxi full of ducks",
    "The moon asking the sun for a favor",
    "A very fancy snail at a race",
    "An alien learning to ride a bike",
    "A detective who is actually a raccoon",
    "A snowman on a beach holiday",
    "A pirate who hates the ocean",
    "A bear trying to open a jar of honey",
    "A superhero whose power is naps",
    "A shark at the dentist",
    "A ghost afraid of the dark",
    "A llama winning a staring contest",
    "A frog giving a motivational speech",
    "A robot making pancakes for breakfast",
    "A dinosaur working in an office",
    "A chicken crossing the road, dramatically",
    "An octopus playing eight drums at once",
    "A squirrel stealing a birthday cake",
    "A wizard who forgot his magic wand",
    "A cat and a fish becoming best friends",
    "A monster hiding under a tiny bed",
    "A turtle racing a sports car",
    "A cow jumping over a fence at night",
    "A pig building a house of bricks",
    "An owl teaching a class of mice",
    "A whale in a swimming pool",
    "A bee late for work",
    "A fox stealing pizza from a picnic",
    "A panda doing karate",
    "A sheep with a very cool haircut",
    "A monster who loves flowers",
    "A duck in a raincoat jumping in puddles",
    "A horse playing the piano",
    "An elephant trying to use a phone",
    "A koala sleeping through a party",
    "A crab running a lemonade stand",
    "A rabbit pulling a carrot from the ground",
    "A snowman melting while smiling",
];

pub const BOT_DRAW_DESCRIPTIONS: [&str; 16] = [
    "A weird creature in the middle of something important.",
    "Someone having a very dramatic day.",
    "A happy scene with too many circles.",
    "I honestly have no idea, but I respect it.",
    "Looks like a party that got out of hand.",
    "A brave hero doing hero things.",
    "An animal, probably. Maybe a snack?",
    "The sky is falling and everyone is fine with it.",
    "One very fancy hat and a lot of lines.",
    "A classic tale of chaos and friendship.",
    "Something round, something pointy, and a dream.",
    "A quiet moment interrupted by nonsense.",
    "A masterpiece of blue squiggles.",
    "It started as a house and became a monster.",
    "Ten out of ten, would frame it.",
    "Two friends, one terrible plan.",
];

pub const BOT_ACCUSATIONS: [&str; 18] = [
    "{x} is way too quiet. Suspicious.",
    "I don't trust {x} one bit.",
    "{x}, what were you doing last night?",
    "Honestly? {x} feels off to me.",
    "I'm just a Villager, but I'm watching {x}.",
    "If I had to vote right now, it'd be {x}.",
    "{x} is definitely hiding something.",
    "Can {x} tell us exactly where they were last night?",
    "Everyone stay calm. But also... {x}.",
    "I have a good feeling about {x}. Everyone else, not so much.",
    "{x} is being suspiciously helpful.",
    "My gut says {x}. My gut is never wrong. Usually.",
    "Let's not rush. But {x} is on my list.",
    "I saw {x} smiling. Smiling is not a defense.",
    "{x} voted weird last round.",
    "Something about {x} doesn't add up.",
    "I'm a Detective and {x} is Not Mafia. Wait, wrong game.",
    "Quiet people are either smart or guilty. {x} is both.",
];

pub const BOT_DEFENSE: [&str; 10] = [
    "I'm Town, I swear!",
    "Me? I was asleep. Obviously.",
    "That's a terrible accusation and you know it.",
    "Vote for me and you'll regret it, I'm just a Villager.",
    "I'm on your side, people!",
    "Whoa, calm down. I'm innocent.",
    "I have no idea what's going on either, honestly.",
    "Fine, suspect me, but hear everyone else out too.",
    "I've said nothing wrong. This is a witch hunt.",
    "If I'm Mafia, then I'm the worst Mafia ever.",
];

pub const BOT_CHATTER: [&str; 10] = [
    "Okay, who's actually the Detective? I'm not.",
    "Let's be smart about this vote.",
    "Coffee break? No? Okay, staying focused.",
    "I have a bad feeling about tonight.",
    "Don't vote yet, let's talk it through.",
    "This is tense. I love it.",
    "Somebody claim something useful!",
    "I was really hoping to survive this one.",
    "That was a rough night.",
    "Let's hear some theories, people.",
];

pub fn random_bot_name(taken: &[String], rng: &mut Rng) -> String {
    let start = rng.below(BOT_NAMES.len());
    for i in 0..BOT_NAMES.len() {
        let n = BOT_NAMES[(start + i) % BOT_NAMES.len()];
        if !taken.iter().any(|t| t == n) {
            return n.to_string();
        }
    }
    format!("Bot {}", rng.below(900) + 100)
}

pub fn normalize_guess(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric() || c.is_whitespace())
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// A playful procedural doodle (used by bots and as a fallback for missing drawings).
pub fn random_drawing(rng: &mut Rng, n_strokes: usize) -> Vec<Stroke> {
    let mut out: Vec<Stroke> = Vec::new();
    let n = n_strokes.clamp(1, 14);
    for _ in 0..n {
        let c = rng.below(6) as u8;
        let sz = if rng.chance(0.25) { 2 } else { 1 };
        let cx = 0.15 + (rng.below(700) as f32) / 1000.0;
        let cy = 0.15 + (rng.below(650) as f32) / 1000.0;
        let kind = rng.below(4);
        let mut pts: Vec<[f32; 2]> = Vec::new();
        match kind {
            0 => {
                let rx = 0.04 + (rng.below(80) as f32) / 1000.0;
                let ry = rx * (0.6 + (rng.below(70) as f32) / 100.0);
                let steps = 14;
                for i in 0..=steps {
                    let a = (i as f32 / steps as f32) * std::f32::consts::TAU;
                    pts.push([cx + rx * a.cos(), cy + ry * a.sin()]);
                }
            }
            1 => {
                let len = 0.10 + (rng.below(120) as f32) / 1000.0;
                let up = rng.chance(0.5);
                let mut x = cx - len * 0.5;
                let mut k = 0;
                while x <= cx + len * 0.5 + 0.001 {
                    let off = if (k % 2 == 0) == up { 0.035 } else { -0.035 };
                    pts.push([x, cy + off]);
                    x += len / 6.0;
                    k += 1;
                }
            }
            2 => {
                let ang = (rng.below(360) as f32).to_radians();
                let len = 0.06 + (rng.below(90) as f32) / 1000.0;
                pts.push([cx - ang.cos() * len, cy - ang.sin() * len]);
                pts.push([cx + ang.cos() * len, cy + ang.sin() * len]);
            }
            _ => {
                let mut x = cx;
                let mut y = cy;
                for _ in 0..12 {
                    pts.push([x, y]);
                    x += ((rng.below(100) as f32) - 50.0) / 1400.0;
                    y += ((rng.below(100) as f32) - 50.0) / 1400.0;
                    x = x.clamp(0.06, 0.94);
                    y = y.clamp(0.06, 0.94);
                }
            }
        }
        for p in pts.iter_mut() {
            p[0] = p[0].clamp(0.02, 0.98);
            p[1] = p[1].clamp(0.02, 0.98);
        }
        out.push(Stroke { c, sz, erase: false, hex: None, fill: false, pts });
    }
    out
}

pub fn mask_word(word: &str, reveal: &[bool]) -> String {
    word.chars()
        .enumerate()
        .map(|(i, c)| {
            if c == ' ' || c == '-' {
                "  ".to_string()
            } else if *reveal.get(i).unwrap_or(&false) {
                format!("{} ", c.to_uppercase())
            } else {
                "_ ".to_string()
            }
        })
        .collect::<String>()
        .trim_end()
        .to_string()
}
