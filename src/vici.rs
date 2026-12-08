use crate::config::{Experimental, Proposals};
use crate::error::Error;
use crate::interface_id::InterfaceIds;
use futures::TryStreamExt;
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, path::Path};
use tracing::debug;

pub struct Client {
    client: rsvici::Client,
    interface_ids: InterfaceIds,
}

impl Client {
    pub async fn connect<P: AsRef<Path>>(path: P) -> Result<Self, Error> {
        let client = rsvici::unix::connect(path).await?;
        Ok(Self {
            client,
            interface_ids: InterfaceIds::default(),
        })
    }
    pub async fn version(&mut self) -> Result<semver::Version, Error> {
        let v: Version = self.client.request("version", ()).await?;
        let v = semver::Version::parse(&v.version)?;
        Ok(v)
    }
    pub async fn load_key(&mut self, key: &[u8]) -> Result<(), Error> {
        let key = Key {
            r#type: "any",
            data: std::str::from_utf8(key)?,
        };
        let res: Status = self.client.request("load-key", key).await?;
        res.parse()
    }
    pub async fn load_conn(
        &mut self,
        name: &str,
        local: Endpoint,
        remote: Endpoint,
        updown: Option<String>,
        fwmark: Option<String>,
        experimental: &Experimental,
        proposals: &Proposals,
    ) -> Result<(), Error> {
        let interface_id = self.interface_ids.allocate(&local.id, &remote.id);
        let conn = Connection::new(
            local,
            remote,
            updown,
            fwmark,
            experimental,
            proposals,
            interface_id,
        );
        let resp: Status = self
            .client
            .request("load-conn", HashMap::from([(name, conn)]))
            .await?;
        resp.parse()
    }
    pub async fn initiate(&mut self, name: &str) -> Result<(), Error> {
        let sas = self.list_sas(name).await?;

        for sa in sas.iter().flat_map(|v| v.values()) {
            if !sa.child_sas.is_empty() || sa.tasks_active.contains(&"CHILD_CREATE".to_string()) {
                return Ok(());
            }
        }

        debug!("initiating sa {}", name);

        let _res: Status = self
            .client
            .request(
                "initiate",
                Initiate {
                    ike: name,
                    child: "default",
                    timeout: -1,
                    init_limits: false,
                },
            )
            .await?;
        Ok(())
    }
    pub async fn terminate(&mut self, name: &str) -> Result<(), Error> {
        let _res: Status = self
            .client
            .request(
                "terminate",
                Terminate {
                    ike: name,
                    timeout: -1,
                },
            )
            .await?;
        Ok(())
    }
    pub async fn get_conns(&mut self) -> Result<Vec<String>, Error> {
        let res: Conns = self.client.request("get-conns", ()).await?;
        Ok(res.conns)
    }
    pub async fn unload_conn(&mut self, name: &str) -> Result<(), Error> {
        let res: Status = self.client.request("unload-conn", Unload { name }).await?;
        res.parse()
    }
    async fn list_sas(&mut self, name: &str) -> Result<Vec<HashMap<String, SA>>, Error> {
        let sas = self.client.stream_request::<ListSAs, SAs>(
            "list-sas",
            "list-sa",
            ListSAs { ike: name },
        );

        Ok(sas.try_collect::<Vec<_>>().await?)
    }
}

#[derive(Debug, Deserialize)]
struct Version {
    version: String,
}

#[derive(Debug, Serialize)]
struct Key<'a, 'b> {
    r#type: &'a str,
    data: &'b str,
}

#[derive(Debug, Deserialize)]
struct Status {
    success: bool,
    errmsg: Option<String>,
}

impl Status {
    fn parse(self) -> Result<(), Error> {
        match self {
            Status { success: true, .. } => Ok(()),
            Status {
                success: false,
                errmsg,
            } => Err(Error::Protocol(errmsg)),
        }
    }
}

#[derive(Debug, Deserialize)]
struct Conns {
    conns: Vec<String>,
}

#[derive(Debug, Serialize)]
struct Unload<'a> {
    name: &'a str,
}

#[derive(Debug, Serialize)]
struct Initiate<'a, 'b> {
    ike: &'a str,
    child: &'b str,
    timeout: isize,
    init_limits: bool,
}

#[derive(Debug, Serialize)]
struct ListSAs<'a> {
    ike: &'a str,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "kebab-case")]
struct SA {
    #[serde(default)]
    tasks_active: Vec<String>,
    child_sas: HashMap<String, serde::de::IgnoredAny>,
}

type SAs = HashMap<String, SA>;

#[derive(Debug, Serialize)]
struct Terminate<'a> {
    ike: &'a str,
    timeout: isize,
}

#[derive(Debug, Serialize)]
struct Child {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    esp_proposals: Vec<String>,
    local_ts: Vec<String>,
    remote_ts: Vec<String>,
    updown: String,
    mode: &'static str,
    dpd_action: &'static str,
    set_mark_out: String,
    start_action: &'static str,
    close_action: &'static str,
    replay_window: &'static str,
}

#[derive(Debug, Serialize)]
struct Authentication {
    auth: &'static str,
    pubkeys: Vec<String>,
    id: String,
}

#[derive(Debug, Serialize)]
struct Connection {
    version: u32,
    local_addrs: Vec<String>,
    remote_addrs: Vec<String>,
    local_port: u16,
    remote_port: u16,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    proposals: Vec<String>,
    // dscp
    encap: bool,
    mobike: bool,
    dpd_delay: u64,
    keyingtries: u32,
    unique: &'static str,
    if_id_in: u32,
    if_id_out: u32,
    local: Authentication,
    remote: Authentication,
    children: HashMap<&'static str, Child>,
}

pub struct Endpoint {
    pub id: String,
    pub addrs: Vec<String>,
    pub port: u16,
    pub pubkey: String,
}

impl Connection {
    fn new(
        local: Endpoint,
        remote: Endpoint,
        updown: Option<String>,
        fwmark: Option<String>,
        experimental: &Experimental,
        proposals: &Proposals,
        interface_id: u32,
    ) -> Self {
        Self {
            version: 2,
            local_addrs: local.addrs,
            remote_addrs: remote.addrs,
            local_port: local.port,
            remote_port: remote.port,
            proposals: proposals.ike.clone(),
            encap: true,
            mobike: false,
            dpd_delay: 10,
            keyingtries: 0,
            unique: "replace",
            if_id_in: interface_id,
            if_id_out: interface_id,
            local: Authentication {
                auth: "pubkey",
                pubkeys: vec![local.pubkey],
                id: local.id,
            },
            remote: Authentication {
                auth: "pubkey",
                pubkeys: vec![remote.pubkey],
                id: remote.id,
            },
            children: HashMap::from([(
                "default",
                Child {
                    esp_proposals: proposals.esp.clone(),
                    local_ts: vec!["0.0.0.0/0".to_string(), "::/0".to_string()],
                    remote_ts: vec!["0.0.0.0/0".to_string(), "::/0".to_string()],
                    updown: updown.unwrap_or_default(),
                    mode: if experimental.iptfs {
                        "iptfs"
                    } else {
                        "tunnel"
                    },
                    dpd_action: "restart",
                    set_mark_out: fwmark.unwrap_or_default(),
                    start_action: if experimental.trap { "trap" } else { "none" },
                    close_action: "none",
                    replay_window: "4096",
                },
            )]),
        }
    }
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn serializes_fixed_interface_ids_without_changing_initiation() {
        for iptfs in [false, true] {
            let endpoint = |id: &str| Endpoint {
                id: id.to_owned(),
                addrs: vec!["192.0.2.1".to_owned()],
                port: 13000,
                pubkey: "public-key".to_owned(),
            };
            let conn = Connection::new(
                endpoint("local"),
                endpoint("remote"),
                Some("/usr/local/bin/updown".to_owned()),
                Some("123".to_owned()),
                &Experimental {
                    iptfs,
                    ..Experimental::default()
                },
                &Proposals::default(),
                u32::MAX - 2,
            );
            let value = serde_json::to_value(conn).unwrap();
            assert_eq!(value["if_id_in"], u32::MAX - 2);
            assert_eq!(value["if_id_out"], u32::MAX - 2);
            let child = &value["children"]["default"];
            assert_eq!(child["mode"], if iptfs { "iptfs" } else { "tunnel" });
            assert_eq!(child["updown"], "/usr/local/bin/updown");
            assert_eq!(child["set_mark_out"], "123");
            assert_eq!(child["start_action"], "none");
            assert!(value.get("proposals").is_none());
            assert!(child.get("esp_proposals").is_none());
        }
    }
}
