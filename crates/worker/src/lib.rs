//! Web Worker: meshed Spalten abseits des Hauptthreads (Auftrag und Ergebnis als bincode).
use std::cell::RefCell;
use wasm_bindgen::prelude::*;
use welt_shared::mesh::{Job, Mesher};
use welt_shared::proto;

thread_local! { static M: RefCell<Mesher> = RefCell::default(); }

#[wasm_bindgen]
pub fn mesh_job(job: &[u8]) -> Vec<u8> {
    let Some(j) = proto::dec::<Job>(job) else { return Vec::new() };
    M.with(|m| proto::enc(&m.borrow_mut().column(&j)))
}
