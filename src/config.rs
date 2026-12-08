use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub organization: String,
    pub common_name: String,
    pub endpoints: Vec<Endpoint>,
    #[serde(default)]
    pub experimental: Experimental,
    /// strongSwan proposals for every connection; empty lists keep the strongSwan defaults.
    #[serde(default)]
    pub proposals: Proposals,
}

#[derive(Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Endpoint {
    pub serial_number: String,
    pub address_family: String,
    pub address: Option<String>,
    pub port: u16,

    pub updown: Option<String>,
    pub fwmark: Option<String>,
}

#[derive(Debug, Deserialize, Serialize, PartialEq, Default)]
#[serde(deny_unknown_fields)]
pub struct Proposals {
    /// IKE proposals, e.g. `aes256gcm16-prfsha384-x25519-ke1_mlkem768`.
    #[serde(default)]
    pub ike: Vec<String>,
    /// ESP proposals of the CHILD_SA.
    #[serde(default)]
    pub esp: Vec<String>,
}

#[derive(Debug, Deserialize, Serialize, PartialEq, Default)]
#[serde(deny_unknown_fields)]
pub struct Experimental {
    #[serde(default)]
    pub iptfs: bool,
    #[serde(default)]
    pub trap: bool,
}
