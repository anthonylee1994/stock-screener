use laravel::prelude::*;

use crate::controllers::screener_controller as screener;

pub fn routes(route: &mut Router) {
    route.get("/screener", screener::screener);
    route.post("/auth", screener::auth);
}
