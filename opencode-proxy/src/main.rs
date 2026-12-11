use axum::{
    body::Body,
    extract::{ws::{Message, WebSocket, WebSocketUpgrade}, Request, State},
    http::{header, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    routing::any,
    Router,
};
use futures_util::{SinkExt, StreamExt};
use http_body_util::BodyExt;
use hyper_util::{client::legacy::Client, rt::TokioExecutor};
use tokio_tungstenite::{connect_async, tungstenite::Message as TMsg};
use tower_http::services::ServeDir;

type HttpClient = Client<hyper_util::client::legacy::connect::HttpConnector, Body>;

const INJECT: &str = r#"<script>new MutationObserver(()=>document.querySelectorAll('img[data-local-image^="/media/"]:not([src])').forEach(i=>i.src=i.dataset.localImage)).observe(document.body,{childList:true,subtree:true})</script></body>"#;

#[tokio::main]
async fn main() {
    let client: HttpClient = Client::builder(TokioExecutor::new()).build_http();
    let app = Router::new()
        .nest_service("/media", ServeDir::new("/srv/opencode-sandbox/share/opencode/media"))
        .fallback(any(proxy))
        .with_state(client);

    let listener = tokio::net::TcpListener::bind("[::]:4097").await.unwrap();
    axum::serve(listener, app).await.unwrap();
}

async fn proxy(State(client): State<HttpClient>, ws: Option<WebSocketUpgrade>, mut req: Request) -> Response {
    let pq = req.uri().path_and_query().map(|v| v.as_str()).unwrap_or("/");
    if let Some(ws) = ws {
        let target = format!("ws://127.0.0.1:4096{pq}");
        return ws.on_upgrade(move |sock| relay_ws(sock, target));
    }

    *req.uri_mut() = format!("http://127.0.0.1:4096{pq}").parse().unwrap();
    req.headers_mut().insert(header::HOST, HeaderValue::from_static("127.0.0.1:4096"));
    if let Some(orig) = req.headers().get(header::ORIGIN).and_then(|v| v.to_str().ok()).map(|s| s.replace(":4097", ":4096")) {
        if let Ok(hv) = HeaderValue::from_str(&orig) {
            req.headers_mut().insert(header::ORIGIN, hv);
        }
    }
    req.headers_mut().insert(header::ACCEPT_ENCODING, HeaderValue::from_static("identity"));

    let Ok(mut res) = client.request(req).await else {
        return StatusCode::BAD_GATEWAY.into_response();
    };

    res.headers_mut().remove(header::CONTENT_SECURITY_POLICY);
    let is_html = res.headers().get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .map(|s| s.contains("text/html"))
        .unwrap_or(false);

    if is_html {
        res.headers_mut().remove(header::CONTENT_LENGTH);
        res.headers_mut().remove(header::TRANSFER_ENCODING);
        let (parts, body) = res.into_parts();
        let Ok(bytes) = body.collect().await else {
            return StatusCode::BAD_GATEWAY.into_response();
        };
        let html = String::from_utf8_lossy(&bytes.to_bytes()).replacen("</body>", INJECT, 1);
        return Response::from_parts(parts, Body::from(html));
    }
    res.map(Body::new)
}

async fn relay_ws(client: WebSocket, target: String) {
    let Ok((upstream, _)) = connect_async(&target).await else { return };
    let (mut c_tx, mut c_rx) = client.split();
    let (mut u_tx, mut u_rx) = upstream.split();
    let c2u = async {
        while let Some(Ok(m)) = c_rx.next().await {
            let tm = match m {
                Message::Text(t) => TMsg::Text(t),
                Message::Binary(b) => TMsg::Binary(b),
                Message::Ping(p) => TMsg::Ping(p),
                Message::Pong(p) => TMsg::Pong(p),
                Message::Close(_) => break,
            };
            if u_tx.send(tm).await.is_err() { break; }
        }
    };
    let u2c = async {
        while let Some(Ok(m)) = u_rx.next().await {
            let cm = match m {
                TMsg::Text(t) => Message::Text(t),
                TMsg::Binary(b) => Message::Binary(b),
                TMsg::Ping(p) => Message::Ping(p),
                TMsg::Pong(p) => Message::Pong(p),
                TMsg::Close(_) => break,
                _ => continue,
            };
            if c_tx.send(cm).await.is_err() { break; }
        }
    };
    tokio::select! { _ = c2u => {}, _ = u2c => {} }
}
