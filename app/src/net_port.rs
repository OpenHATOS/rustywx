//! Shared transport for fixed-id HTTP requests backed by `reqwest` + `tokio`.

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};
use std::time::Duration;

#[derive(Clone)]
pub enum NetPoll {
    Pending,
    Done(Result<Vec<u8>, String>),
    Missing,
}

/// A get always cancels the previous entry before starting a fresh request.
pub trait NetPort {
    fn get(&mut self, id: &str, url: &str, headers: &[(&str, &str)]) {
        self.cancel(id);
        self.start_get(id, url, headers);
    }
    fn start_get(&mut self, id: &str, url: &str, headers: &[(&str, &str)]);
    fn poll(&mut self, id: &str) -> NetPoll;
    /// Whether `id` has a finished response. Must not copy the body, so a
    /// caller can wait on several ids without re-cloning completed ones.
    fn is_done(&mut self, id: &str) -> bool;
    fn cancel(&mut self, id: &str);
}

enum Entry {
    InFlight(tokio::task::JoinHandle<()>),
    Done(Result<Vec<u8>, String>),
}

static CLIENT: LazyLock<reqwest::Client> = LazyLock::new(|| {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .build()
        .expect("reqwest client")
});

static REQUESTS: LazyLock<Mutex<HashMap<String, Entry>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

pub struct HttpNet;

impl NetPort for HttpNet {
    fn start_get(&mut self, id: &str, url: &str, headers: &[(&str, &str)]) {
        let mut req = CLIENT.get(url);
        for &(name, value) in headers {
            req = req.header(name, value);
        }
        let id_owned = id.to_owned();
        let id_key = id_owned.clone();
        let handle = tokio::spawn(async move {
            let result = match req.send().await {
                Ok(resp) => {
                    let status = resp.status();
                    if status.is_success() {
                        resp.bytes()
                            .await
                            .map(|b| b.to_vec())
                            .map_err(|e| e.to_string())
                    } else {
                        Err(format!("HTTP {}", status.as_u16()))
                    }
                }
                Err(e) => Err(e.to_string()),
            };
            let mut map = REQUESTS.lock().expect("requests lock");
            if map.contains_key(&id_owned) {
                map.insert(id_owned, Entry::Done(result));
            }
        });
        REQUESTS
            .lock()
            .expect("requests lock")
            .insert(id_key, Entry::InFlight(handle));
    }

    fn poll(&mut self, id: &str) -> NetPoll {
        let map = REQUESTS.lock().expect("requests lock");
        match map.get(id) {
            None => NetPoll::Missing,
            Some(Entry::InFlight(_)) => NetPoll::Pending,
            Some(Entry::Done(res)) => NetPoll::Done(res.clone()),
        }
    }

    fn is_done(&mut self, id: &str) -> bool {
        let map = REQUESTS.lock().expect("requests lock");
        matches!(map.get(id), Some(Entry::Done(_)))
    }

    fn cancel(&mut self, id: &str) {
        let removed = REQUESTS.lock().expect("requests lock").remove(id);
        if let Some(Entry::InFlight(handle)) = removed {
            handle.abort();
        }
    }
}

#[cfg(test)]
#[derive(Default)]
pub(crate) struct FakeNet {
    pub live: std::collections::HashSet<String>,
    pub fired: Vec<(String, String)>,
    pub headers: Vec<Vec<(String, String)>>,
    pub ignored: Vec<String>,
    pub responses: std::collections::HashMap<String, NetPoll>,
    pub cancelled: Vec<String>,
    /// Completed bodies handed out by `poll` (each one is a body copy).
    pub body_copies: usize,
}
#[cfg(test)]
impl FakeNet {
    pub fn evict(&mut self, id: &str) {
        self.live.remove(id);
        self.responses.remove(id);
    }
    pub fn respond(&mut self, id: &str, poll: NetPoll) {
        self.responses.insert(id.to_owned(), poll);
    }
}
#[cfg(test)]
impl NetPort for FakeNet {
    fn start_get(&mut self, id: &str, url: &str, headers: &[(&str, &str)]) {
        if !self.live.insert(id.to_owned()) {
            self.ignored.push(id.to_owned());
            return;
        }
        self.fired.push((id.to_owned(), url.to_owned()));
        self.headers.push(
            headers
                .iter()
                .map(|(a, b)| (a.to_string(), b.to_string()))
                .collect(),
        );
    }
    fn poll(&mut self, id: &str) -> NetPoll {
        if !self.live.contains(id) {
            return NetPoll::Missing;
        }
        let poll = self.responses.get(id).cloned().unwrap_or(NetPoll::Pending);
        if matches!(poll, NetPoll::Done(_)) {
            self.body_copies += 1;
        }
        poll
    }
    fn is_done(&mut self, id: &str) -> bool {
        self.live.contains(id) && matches!(self.responses.get(id), Some(NetPoll::Done(_)))
    }
    fn cancel(&mut self, id: &str) {
        if self.live.remove(id) {
            self.responses.remove(id);
            self.cancelled.push(id.to_owned());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn get_cancels_cached_response_and_preserves_headers() {
        let mut net = FakeNet::default();
        net.get("borders", "old", &[]);
        net.respond("borders", NetPoll::Done(Ok(b"old".to_vec())));
        net.get("borders", "new", &[("Accept", "application/json")]);
        assert!(matches!(net.poll("borders"), NetPoll::Pending));
        assert_eq!(net.cancelled, ["borders"]);
        assert!(net.ignored.is_empty());
        assert_eq!(
            net.headers[1],
            [("Accept".into(), "application/json".into())]
        );
    }

    #[test]
    fn http_net_missing_and_cancel_are_safe() {
        let mut net = HttpNet;
        assert!(matches!(net.poll("nonexistent-id"), NetPoll::Missing));
        assert!(!net.is_done("nonexistent-id"));
        net.cancel("nonexistent-id");
    }
}
