//! Integrated US stock screener: Finviz fundamentals, Yahoo Finance technicals
//! and a weighted total score, served over HTTP from a SQLite snapshot.

mod app;
mod config;
pub mod controllers;
pub mod models;
pub mod routes;
pub mod services;
pub mod testing;
pub mod utils;

pub use app::{configure, create, init_logging};
