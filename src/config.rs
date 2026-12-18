use serde::{Deserialize, Deserializer, Serialize};

#[derive(Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub organization: String,
    pub common_name: String,
    pub endpoints: Vec<Endpoint>,
    #[serde(default)]
    pub proposals: Proposals,
    #[serde(default)]
    pub experimental: Experimental,
}

#[derive(Debug, Deserialize, Serialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Proposals {
    #[serde(deserialize_with = "proposal_list")]
    pub ike: Vec<String>,
    #[serde(deserialize_with = "proposal_list")]
    pub esp: Vec<String>,
}

impl Default for Proposals {
    fn default() -> Self {
        Self {
            ike: vec![
                "aes256gcm16-prfsha384-ecp384-ke1_mlkem1024".into(),
                "default".into(),
            ],
            esp: vec!["aes256gcm16-ecp384-ke1_mlkem1024".into(), "default".into()],
        }
    }
}

fn proposal_list<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<String>, D::Error> {
    let proposals = Vec::<String>::deserialize(deserializer)?;
    // An empty VICI list would silently enable strongSwan's default proposals.
    if proposals.is_empty()
        || proposals
            .iter()
            .any(|p| p.trim().is_empty() || p.contains(','))
    {
        return Err(serde::de::Error::custom(
            "expected a non-empty array with one strongSwan proposal per entry",
        ));
    }
    Ok(proposals)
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
pub struct Experimental {
    #[serde(default)]
    pub iptfs: bool,
    #[serde(default)]
    pub trap: bool,
}

#[cfg(test)]
mod test {
    use super::*;
    use serde_json::json;

    #[test]
    fn rejects_empty_or_comma_joined_proposals() {
        for invalid in [
            json!({"ike": []}),
            json!({"esp": []}),
            json!({"ike": [" "]}),
            json!({"esp": ["aes256gcm16,default"]}),
        ] {
            assert!(serde_json::from_value::<Proposals>(invalid).is_err());
        }
    }
}
