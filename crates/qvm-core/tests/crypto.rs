//! The signature schemes against published vectors and a second implementation.

use fips204::ml_dsa_44;
use fips204::traits::{KeyGen, SerDes, Signer, Verifier};
use qvm_core::crypto::{KeyPair, Scheme, address, verify};
use serde_json::Value;

fn vectors(name: &str) -> Vec<Value> {
    let path = format!("{}/tests/vectors/{name}.json", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}
fn bytes(v: &Value, key: &str) -> Vec<u8> {
    hex::decode(v[key].as_str().unwrap()).unwrap()
}

#[test]
fn ml_dsa_key_generation_matches_nist() {
    let all = vectors("ml-dsa-44-keygen");
    assert_eq!(all.len(), 25);
    for v in all {
        let key = KeyPair::from_seed(Scheme::MlDsa44, &bytes(&v, "seed").try_into().unwrap());
        assert_eq!(key.public_key(), bytes(&v, "pk"), "case {}", v["tcId"]);
    }
}

/// These call the library directly, because NIST's cases use context strings and
/// expanded keys, which QVM does not.
#[test]
#[allow(deprecated)]
fn ml_dsa_signing_matches_nist() {
    use ml_dsa::{ExpandedSigningKey, MlDsa44};
    let all = vectors("ml-dsa-44-siggen");
    assert_eq!(all.len(), 30);
    for v in all {
        let key = ExpandedSigningKey::<MlDsa44>::from_expanded(bytes(&v, "sk").as_slice().try_into().unwrap());
        let (message, context) = (bytes(&v, "message"), bytes(&v, "context"));
        let randomness: [u8; 32] = if v["deterministic"] == true { [0; 32] } else { bytes(&v, "rnd").try_into().unwrap() };
        let signature = key.sign_internal(&[&[0, context.len() as u8], &context, &message], &randomness.into());
        assert_eq!(signature.encode().to_vec(), bytes(&v, "signature"), "case {}", v["tcId"]);
    }
}

#[test]
fn ml_dsa_verification_matches_nist() {
    use ml_dsa::{MlDsa44, Signature, VerifyingKey};
    let all = vectors("ml-dsa-44-sigver");
    assert_eq!((all.len(), all.iter().filter(|v| v["testPassed"] == true).count()), (15, 3));
    for v in all {
        let key = VerifyingKey::<MlDsa44>::decode(bytes(&v, "pk").as_slice().try_into().unwrap());
        let valid = Signature::<MlDsa44>::try_from(bytes(&v, "signature").as_slice())
            .is_ok_and(|s| key.verify_with_context(&bytes(&v, "message"), &bytes(&v, "context"), &s));
        assert_eq!(valid, v["testPassed"] == true, "case {}: {}", v["tcId"], v["reason"]);
    }
}

/// Our own functions against `fips204`, an unrelated implementation, in both directions.
#[test]
fn ml_dsa_agrees_with_a_second_implementation() {
    for i in 0..20u8 {
        let (seed, message) = ([i; 32], vec![i; i as usize * 7]);
        let ours = KeyPair::from_seed(Scheme::MlDsa44, &seed);
        let (their_public, their_secret) = ml_dsa_44::KG::keygen_from_seed(&seed);
        assert_eq!(ours.public_key(), their_public.clone().into_bytes());

        let signature: [u8; 2420] = ours.sign(&message).unwrap().try_into().unwrap();
        assert!(their_public.verify(&message, &signature, &[]));
        let signature = their_secret.try_sign(&message, &[]).unwrap();
        assert!(verify(Scheme::MlDsa44, ours.public_key(), &message, &signature));
        assert!(!verify(Scheme::MlDsa44, ours.public_key(), b"another message", &signature));
    }
}

/// RFC 8032, section 7.1, tests 1 to 3.
#[test]
fn ed25519_matches_rfc_8032() {
    for (seed, public_key, message, signature) in [
        (
            "9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60",
            "d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a",
            "",
            "e5564300c360ac729086e2cc806e828a84877f1eb8e5d974d873e065224901555fb8821590a33bacc61e39701cf9b46bd25bf5f0595bbe24655141438e7a100b",
        ),
        (
            "4ccd089b28ff96da9db6c346ec114e0f5b8a319f35aba624da8cf6ed4fb8a6fb",
            "3d4017c3e843895a92b70aa74d1b7ebc9c982ccf2ec4968cc0cd55f12af4660c",
            "72",
            "92a009a9f0d4cab8720e820b5f642540a2b27b5416503f8fb3762223ebdb69da085ac1e43e15996e458f3613d0f11d8c387b2eaeb4302aeeb00d291612bb0c00",
        ),
        (
            "c5aa8df43f9f837bedb7442f31dcb7b166d38535076f094b85ce3a2e0b4458f7",
            "fc51cd8e6218a1a38da47ed00230f0580816ed13ba3303ac5deb911548908025",
            "af82",
            "6291d657deec24024827e69c3abe01a30ce548a284743a445e3680d7db5ac3ac18ff9b538d16f290ae67f760984dc6594a7c15e9716ed28dc027beceea1ec40a",
        ),
    ] {
        let h = |s: &str| hex::decode(s).unwrap();
        let key = KeyPair::from_seed(Scheme::Ed25519, &h(seed).try_into().unwrap());
        assert_eq!(key.public_key(), h(public_key));
        assert_eq!(key.sign(&h(message)).unwrap(), h(signature));
        assert!(verify(Scheme::Ed25519, &h(public_key), &h(message), &h(signature)));
    }
}

#[test]
fn any_change_breaks_a_signature() {
    for scheme in Scheme::ALL {
        let (key, other) = (KeyPair::generate(scheme).unwrap(), KeyPair::generate(scheme).unwrap());
        let message = b"pay bob 250";
        let signature = key.sign(message).unwrap();
        assert_eq!((key.public_key().len(), signature.len()), (scheme.public_key_len(), scheme.signature_len()));
        assert!(verify(scheme, key.public_key(), message, &signature));
        assert!(!verify(scheme, other.public_key(), message, &signature));
        for bit in 0..message.len() * 8 {
            let mut changed = message.to_vec();
            changed[bit / 8] ^= 1 << (bit % 8);
            assert!(!verify(scheme, key.public_key(), &changed, &signature));
        }
        for i in 0..signature.len() {
            let mut changed = signature.clone();
            changed[i] ^= 1 << (i % 8);
            assert!(!verify(scheme, key.public_key(), message, &changed), "{scheme} byte {i}");
        }
        for size in [0, 1, signature.len() - 1, signature.len() + 1] {
            let resized: Vec<u8> = signature.iter().copied().chain([0]).take(size).collect();
            assert!(!verify(scheme, key.public_key(), message, &resized));
            assert!(!verify(scheme, &resized, message, &signature));
        }
    }
}

#[test]
fn seeds_restore_keys_and_schemes_never_share_an_address() {
    let mut seen = std::collections::BTreeSet::new();
    for scheme in Scheme::ALL {
        let key = KeyPair::generate(scheme).unwrap();
        assert_eq!(KeyPair::from_seed(scheme, &key.seed()).public_key(), key.public_key());
        assert_eq!(address(scheme, key.public_key()), key.address());
        assert!(seen.insert(key.address()));
    }
    assert_ne!(address(Scheme::Ed25519, &[7; 32]), address(Scheme::MlDsa44, &[7; 32]));
}

/// ML-DSA signing here is hedged with fresh randomness; Ed25519 has none by design.
#[test]
fn only_ml_dsa_signatures_vary() {
    for scheme in Scheme::ALL {
        let key = KeyPair::generate(scheme).unwrap();
        assert_eq!(key.sign(b"m").unwrap() == key.sign(b"m").unwrap(), scheme == Scheme::Ed25519);
    }
}
