use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos::__reexports::wasm_bindgen_futures::JsFuture;
use leptos::wasm_bindgen::JsCast;
use leptos::web_sys::Response;

use rand::distr::{weighted::WeightedIndex, Distribution};
use rand::rng;
use serde::{Deserialize, Serialize};

/// A single flash‑card parsed from a CSV row.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Flashcard {
    pub question: String,
    pub answer: String,
    /// Number of times the user marked this card as **correct**.
    pub correct_count: u32,
    /// Total number of times this card has been shown.
    pub total_count: u32,
}

impl Flashcard {
    pub fn new(question: String, answer: String) -> Self {
        Self {
            question,
            answer,
            correct_count: 0,
            total_count: 0,
        }
    }

    /// Accuracy ∈ [0,1]. If the card has never been shown, accuracy is 0.0 so that
    /// brand‑new cards will be prioritised a bit less than cards the user keeps
    /// getting wrong.
    pub fn accuracy(&self) -> f32 {
        if self.total_count == 0 {
            0.0
        } else {
            self.correct_count as f32 / self.total_count as f32
        }
    }
}

/// Parse a CSV (String) into a vector of `Flashcard`s.
/// The CSV MUST have at least 2 columns: *question*, *answer*.
/// Extra columns are ignored.
pub fn load_csv(src: &str) -> Result<Vec<Flashcard>, csv::Error> {
    let mut rdr = csv::ReaderBuilder::new().from_reader(src.as_bytes());
    let mut cards = Vec::new();
    for result in rdr.records() {
        let record = result?;
        if record.len() < 2 {
            continue;
        }
        let question = record[0].to_string();
        let answer = record[1].to_string();
        cards.push(Flashcard::new(question, answer));
    }
    Ok(cards)
}

/// Roulette‑wheel selection biased toward **low accuracy** cards.
/// Returns an index into the slice.
pub fn select_next(cards: &[Flashcard]) -> Option<usize> {
    if cards.is_empty() {
        return None;
    }
    let weights: Vec<f32> = cards.iter().map(|c| 1.0 - c.accuracy()).collect();
    let dist = WeightedIndex::new(&weights).ok()?;
    Some(dist.sample(&mut rng()))
}

#[component]
fn FlashcardView(card: Flashcard, on_answered: Callback<(bool, Flashcard)>) -> impl IntoView {
    let show_answer = RwSignal::new(false);

    let next_correct = {
        let on_answered = on_answered.clone();
        let card = card.clone();
        move |_| {
            on_answered.run((true, card.clone()));
        }
    };

    let next_wrong = {
        let card = card.clone();
        move |_| {
            on_answered.run((false, card.clone()));
        }
    };

    view! {
        <div class="max-w-xl mx-auto mt-10 p-6 bg-white rounded-2xl shadow-xl">
            <h2 class="text-xl font-semibold mb-4">{card.question.clone()}</h2>
            {move || {
                if *show_answer.read() {
                    view! { <p class="text-lg mb-6 text-gray-700">{card.answer.clone()}</p> }
                        .into_any()
                } else {
                    view! {
                        <button
                            class="px-4 py-2 bg-blue-600 text-white rounded-xl"
                            on:click=move |_| show_answer.set(true)
                        >
                            Show Answer
                        </button>
                    }
                        .into_any()
                }
            }}
            <Show when=move || *show_answer.read()>
                <div class="space-x-4">
                    <button
                        class="px-4 py-2 bg-green-600 text-white rounded-xl"
                        on:click=next_correct.clone()
                    >
                        I was correct
                    </button>
                    <button class="px-4 py-2 bg-red-600 text-white rounded-xl" on:click=next_wrong.clone()>
                        I was wrong
                    </button>
                </div>
            </Show>
        </div>
    }
}

#[component]
fn App() -> impl IntoView {
    let cards = RwSignal::new(vec![]);
    let current = RwSignal::new(None);

    // load csv once
    spawn_local(async move {
        // Read CSV URL from location hash
        let hash = window().location().hash().unwrap_or_default();
        let url = hash.trim_start_matches('#');
        // Fetch CSV
        let resp_val = JsFuture::from(window().fetch_with_str(url)).await.unwrap();
        let resp: Response = resp_val.dyn_into().unwrap();
        let text_val = JsFuture::from(resp.text().unwrap()).await.unwrap();
        let text = text_val.as_string().unwrap_or_default();

        let mut loaded = load_csv(&text).unwrap();
        // attach stored stats
        /*
        let db = open_db().await.unwrap();
        for c in &mut loaded {
            if let Ok(stat) = get_stat(&db, &c.question).await {
                c.correct_count = stat.correct;
                c.total_count = stat.total;
            }
        }
        */
        let idx = select_next(&loaded).unwrap();
        current.set(Some(loaded[idx].clone()));
        cards.set(loaded);
        // pick first
    });

    let answered = {
        let cards = cards.clone();
        let current = current.clone();
        Callback::new(move |(was_correct, card): (bool, Flashcard)| {
            let mut all = cards.get();
            if let Some(pos) = all.iter().position(|c| c.question == card.question) {
                let mut updated = all.remove(pos);
                updated.total_count += 1;
                if was_correct {
                    updated.correct_count += 1;
                }
                /*
                // writeback to IndexedDB
                spawn_local(async move {
                    let db = open_db().await.unwrap();
                    let stat = Stat { correct: updated.correct_count, total: updated.total_count };
                    let _ = put_stat(&db, &updated.question, &stat).await;
                });
                */
                all.insert(pos, updated.clone());
                if let Some(idx) = select_next(&all) {
                    current.set(Some(cards.get()[idx].clone()));
                }
                cards.set(all);
                // pick next
            }
        })
    };

    let is_loaded = move || current.get().is_some();

    view! {
        <main>
            {move || {
                if is_loaded() {
                    view! { <FlashcardView card=current.get().unwrap() on_answered=answered /> }
                        .into_any()
                } else {
                    view! { <p>Loading...</p> }.into_any()
                }
            }}
        </main>
    }
}

fn main() {
    console_error_panic_hook::set_once();
    mount_to_body(App);
}
