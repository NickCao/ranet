use const_oid::{db::rfc8410::ID_ED_25519, ObjectIdentifier};
use ed25519_dalek::{
    pkcs8::{EncodePublicKey, Error, KeyError, PrivateKeyInfoRef},
    SigningKey,
};
use ml_dsa::{Keypair, MlDsa65};
use p384::{elliptic_curve::sec1::ToSec1Point, SecretKey};
use x509_cert::{
    der::{
        asn1::BitStringRef,
        pem::{LineEnding, PemLabel},
        EncodePem, SecretDocument,
    },
    spki::{self, SubjectPublicKeyInfoRef},
};

const MLDSA65_ECDSA_P384: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.3.6.1.5.5.7.6.46");

/// Derive a raw public key from an Ed25519 or ML-DSA-65 + ECDSA P-384 PKCS#8 PEM key.
pub fn private_key_to_public(pem: &str) -> Result<String, Error> {
    let (label, der) = SecretDocument::from_pem(pem)?;
    PrivateKeyInfoRef::validate_pem_label(label)?;
    let key = PrivateKeyInfoRef::try_from(der.as_bytes())?;

    match key.algorithm.oid {
        ID_ED_25519 => Ok(SigningKey::try_from(key)?
            .verifying_key()
            .to_public_key_pem(LineEnding::LF)?),
        MLDSA65_ECDSA_P384 => composite_public_key(key),
        oid => Err(spki::Error::OidUnknown { oid }.into()),
    }
}

fn composite_public_key(key: PrivateKeyInfoRef<'_>) -> Result<String, Error> {
    if key.algorithm.parameters.is_some() {
        return Err(Error::ParametersMalformed);
    }

    // RFC 10073: the private key is a 32-byte ML-DSA seed followed by a SEC1 ECPrivateKey.
    let (seed, ec_der) = key
        .private_key
        .as_bytes()
        .split_first_chunk::<32>()
        .ok_or(KeyError::TooShort)?;
    let ecdsa_key = SecretKey::from_sec1_der(ec_der).map_err(|_| KeyError::Invalid)?;
    let ecdsa_public = ecdsa_key.public_key().to_sec1_point(false);
    let mldsa_public = ml_dsa::SigningKey::<MlDsa65>::from_seed(seed.into())
        .verifying_key()
        .encode();

    let public_key = [mldsa_public.as_slice(), ecdsa_public.as_bytes()].concat();
    Ok(SubjectPublicKeyInfoRef {
        algorithm: key.algorithm,
        subject_public_key: BitStringRef::from_bytes(&public_key)?,
    }
    .to_pem(LineEnding::LF)?)
}

#[cfg(test)]
mod test {
    use indoc::indoc;
    use sha2::{Digest, Sha256};
    use x509_cert::der::Document;

    #[test]
    fn private_key_to_public() {
        let private_key = indoc! {"
            -----BEGIN PRIVATE KEY-----
            MC4CAQAwBQYDK2VwBCIEIHJiQXiRUBti6HjAxgz3p2ZwIJNjPT/P5iuYPYLhOylO
            -----END PRIVATE KEY-----
        "};

        let public_key = super::private_key_to_public(private_key).unwrap();

        insta::assert_yaml_snapshot!(public_key);
    }

    #[test]
    fn derives_mldsa65_ecdsa_p384_public_key() {
        // RFC 10073 test vector for id-MLDSA65-ECDSA-P384-SHA512.
        let private_key = indoc! {"
            -----BEGIN PRIVATE KEY-----
            MHECAQAwCgYIKwYBBQUHBi4EYBgc2VRq4ArYzXexbTc6MZs11RHB5IvTUnJu30rC
            aJKgMD4CAQEEMB4IoETfLrIIo2cGUavV6NMLuWnmrmIH5E0yhpjxX6KJs+BSQacJ
            pOaEVRwfHsq7R6AHBgUrgQQAIg==
            -----END PRIVATE KEY-----
        "};

        let public_key = super::private_key_to_public(private_key).unwrap();
        let (label, der) = Document::from_pem(&public_key).unwrap();
        assert_eq!(label, "PUBLIC KEY");
        assert_eq!(
            hex::encode(Sha256::digest(der.as_bytes())),
            "0b77f4d31bdf017e8c4be3b2fe4731b980d1c23d0019ffdb5e10337aff8575dc",
        );
    }
}
