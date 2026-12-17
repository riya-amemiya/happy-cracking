use std::collections::{HashMap, VecDeque};

use hc_tls_provider::kx::Group;

use crate::suites::Suite;

const MAX_SERVERS: usize = 256;
const MAX_TICKETS: usize = 8;

pub struct Ticket {
    pub suite: Suite,
    pub identity: Vec<u8>,
    pub psk: Vec<u8>,
    pub age_add: u32,
    pub lifetime: u32,
    pub received_ms: u64,
}

impl Ticket {
    pub fn expired(&self, now_ms: u64) -> bool {
        self.lifetime != 0 && self.received_ms / 1000 + u64::from(self.lifetime) < now_ms / 1000
    }
}

#[derive(Clone)]
pub struct Tls12Session {
    pub suite: Suite,
    pub session_id: Vec<u8>,
    pub ticket: Vec<u8>,
    pub master: Vec<u8>,
    pub ems: bool,
    pub lifetime: u32,
    pub received: u64,
}

impl Tls12Session {
    pub fn expired(&self, now: u64) -> bool {
        self.lifetime != 0 && self.received + u64::from(self.lifetime) < now
    }
}

#[derive(Default)]
struct Entry {
    tickets: VecDeque<Ticket>,
    tls12: Option<Tls12Session>,
    kx_hint: Option<Group>,
}

#[derive(Default)]
pub struct Cache {
    entries: HashMap<String, Entry>,
    order: VecDeque<String>,
}

impl Cache {
    fn entry(&mut self, key: &str) -> &mut Entry {
        if !self.entries.contains_key(key) {
            if self.order.len() >= MAX_SERVERS
                && let Some(oldest) = self.order.pop_front()
            {
                self.entries.remove(&oldest);
            }
            self.order.push_back(key.to_string());
        }
        self.entries.entry(key.to_string()).or_default()
    }

    pub fn take_ticket(&mut self, key: &str) -> Option<Ticket> {
        self.entries.get_mut(key)?.tickets.pop_back()
    }

    pub fn add_ticket(&mut self, key: &str, ticket: Ticket) {
        let tickets = &mut self.entry(key).tickets;
        tickets.push_back(ticket);
        if tickets.len() > MAX_TICKETS {
            tickets.pop_front();
        }
    }

    pub fn tls12(&self, key: &str) -> Option<Tls12Session> {
        self.entries.get(key)?.tls12.clone()
    }

    pub fn set_tls12(&mut self, key: &str, session: Tls12Session) {
        self.entry(key).tls12 = Some(session);
    }

    pub fn remove_tls12(&mut self, key: &str) {
        if let Some(entry) = self.entries.get_mut(key) {
            entry.tls12 = None;
        }
    }

    pub fn kx_hint(&self, key: &str) -> Option<Group> {
        self.entries.get(key)?.kx_hint
    }

    pub fn set_kx_hint(&mut self, key: &str, group: Group) {
        self.entry(key).kx_hint = Some(group);
    }
}
