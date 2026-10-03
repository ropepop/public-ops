//! Component listener for executable auth journey tests. Every handler and state
//! boundary is production code; the journey fixture supplies loopback peers.
use axum::{Router, body::Body, extract::State, http::Request, response::Response, routing::any};
use std::sync::Arc;
use ticket_remote::{
    app::{App, RequestContext, empty},
    auth_routes,
    config::Config,
    monitoring,
};

async fn handle(State(app): State<Arc<App>>, request: Request<Body>) -> Response {
    let path = request.uri().path().to_owned();
    let mut context = RequestContext::new(request, "127.0.0.1:1".parse().unwrap());
    let response = match auth_routes::handle(&app, &mut context, &path).await {
        Some(response) => response,
        None if path == "/api/v1/activity" => {
            ticket_remote::activity::handle(&app, &mut context).await
        }
        None => monitoring::handle(&app, &mut context, &path)
            .await
            .unwrap_or_else(|| empty(404)),
    };
    context.finish(response)
}
#[tokio::main]
async fn main() {
    let config = Config::load().unwrap();
    let listener = tokio::net::TcpListener::bind((config.bind_addr.as_str(), config.port))
        .await
        .unwrap();
    let app = Arc::new(App::new(config).unwrap());
    app.bootstrap().await.unwrap();
    let (stop, stopped) = tokio::sync::watch::channel(false);
    let push = tokio::spawn(monitoring::run(app.clone(), stopped));
    axum::serve(
        listener,
        Router::new().fallback(any(handle)).with_state(app),
    )
    .with_graceful_shutdown(async {
        let _ = tokio::signal::ctrl_c().await;
    })
    .await
    .unwrap();
    stop.send_replace(true);
    push.await.unwrap();
}
