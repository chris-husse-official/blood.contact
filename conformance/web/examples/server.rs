//! `demo/server` in Rust: `server PORT`.

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};
use tokio::net::TcpListener;
use tokio::signal::unix::{SignalKind, signal};

#[derive(Clone, Serialize)]
struct Note {
    id: u64,
    text: String,
    tags: Vec<String>,
}

#[derive(Deserialize)]
struct NewNote {
    text: String,
    tags: Vec<String>,
}

type Notes = Arc<Mutex<Vec<Note>>>;

async fn add(State(notes): State<Notes>, Json(new): Json<NewNote>) -> Response {
    let mut all = notes.lock().unwrap();
    let note = Note { id: all.len() as u64, text: new.text, tags: new.tags };
    all.push(note.clone());
    drop(all);
    (StatusCode::CREATED, Json(note)).into_response()
}

async fn show(State(notes): State<Notes>, Path(id): Path<u64>) -> Response {
    let found = notes.lock().unwrap().get(id as usize).cloned();
    match found {
        Some(note) => Json(note).into_response(),
        None => (StatusCode::NOT_FOUND, "no such note").into_response(),
    }
}

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let port = std::env::args().nth(1).expect("usage: server PORT");
    let notes = Notes::default();
    let router = Router::new()
        .route("/", get(|| async { "hello" }))
        .route("/notes", post(add))
        .route("/notes/{id}", get(show))
        .with_state(notes.clone());
    let mut terminate = signal(SignalKind::terminate())?;
    let mut interrupt = signal(SignalKind::interrupt())?;
    let listener = TcpListener::bind(format!("127.0.0.1:{port}")).await?;
    println!("http://{}", listener.local_addr()?);
    let stop = async move {
        tokio::select! { _ = terminate.recv() => {}, _ = interrupt.recv() => {} }
    };
    axum::serve(listener, router).with_graceful_shutdown(stop).await?;
    println!("{} notes at the end", notes.lock().unwrap().len());
    Ok(())
}
