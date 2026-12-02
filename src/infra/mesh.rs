use super::{config::Config, metrics::Metrics};
use crate::net::wire::invalid;
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use std::{
    io,
    sync::{
        Arc,
        atomic::Ordering::Relaxed,
    },
    time::Duration,
};
use uuid::Uuid;

#[derive(Serialize, Deserialize)]
struct Chat {
    node: Uuid,
    text: String,
}
fn env(key: &str) -> io::Result<String> {
    std::env::var(key).map_err(|_| invalid("connector environment variable missing"))
}
pub trait MeshHost: Send + Sync + 'static {
    fn node_id(&self) -> Uuid;
    fn config(&self) -> &Config;
    fn metrics(&self) -> &Metrics;
    fn attach_chat(&self, sender: tokio::sync::mpsc::Sender<String>);
    fn announce_chat(&self, text: String);
    fn stopping(&self) -> bool;
    fn world_names(&self) -> Vec<String>;
}

pub async fn start(manager: Arc<impl MeshHost>) -> io::Result<()> {
    let node = manager.node_id();
    if let Some(key) = &manager.config().nats_url_env {
        let bus = async_nats::connect(env(key)?)
            .await
            .map_err(io::Error::other)?;
        let mut sub = bus
            .subscribe("coral.v1.chat")
            .await
            .map_err(io::Error::other)?;
        bus.flush().await.map_err(io::Error::other)?;
        let (tx, mut rx) = tokio::sync::mpsc::channel::<String>(1024);
        manager.attach_chat(tx);
        let mgr = manager.clone();
        tokio::spawn(async move {
            loop {
                tokio::select! {
                    Some(text)=rx.recv()=>{if let Ok(body)=serde_json::to_vec(&Chat{node,text}) && let Err(e)=bus.publish("coral.v1.chat",body.into()).await{eprintln!("Global chat publish failed: {e}");}}
                    value=sub.next()=>{let Some(m)=value else{break;};if m.payload.len()<=4096 && let Ok(c)=serde_json::from_slice::<Chat>(&m.payload) && c.node!=node && c.text.len()<=1024{mgr.announce_chat(c.text);}}
                }
                if mgr.stopping() {
                    break;
                }
            }
        });
    }
    if let Some(key) = &manager.config().redis_url_env {
        let client = redis::Client::open(env(key)?).map_err(io::Error::other)?;
        let mut conn = redis::aio::ConnectionManager::new(client)
            .await
            .map_err(io::Error::other)?;
        let mgr = manager.clone();
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_secs(2));
            let key = format!("coral:v1:nodes:{node}");
            loop {
                interval.tick().await;
                if mgr.stopping() {
                    break;
                }
                let state = serde_json::json!({"node":node,"players":mgr.metrics().players.load(Relaxed),"capacity":mgr.config().max_players,"worlds":mgr.world_names()});
                let result: redis::RedisResult<()> = redis::cmd("SET")
                    .arg(&key)
                    .arg(state.to_string())
                    .arg("EX")
                    .arg(8)
                    .query_async(&mut conn)
                    .await;
                if let Err(e) = result {
                    eprintln!("Heartbeat error: {e}");
                }
            }
        });
    }
    Ok(())
}
