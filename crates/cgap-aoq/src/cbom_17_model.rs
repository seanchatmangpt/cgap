//! CycloneDX 1.7 CBOM specification admission model (`#![no_std]`, zero-dep).
//!
//! Fail-closed validator requiring:
//! - `bom_format == "CycloneDX"`
//! - `spec_version == "1.7"` (explicitly refusing `"1.6"` relabeling)
//! - `schema_verified == true`
//! - `component_count >= 18`
//! - all 18/18 required CycloneDX 1.7 cryptographic fields present and non-empty
//! - profile `0x0014` (`CNSA2-NSS`) algorithm admissibility via closed allowlist
//!   (rejecting `SLH-DSA`, `HSS`, `XMSSMT`, `ML-KEM-768`, `ML-DSA-65`, and any
//!   other non-allowlisted algorithm with `0xE820`).

use crate::cnsa2_allowlist::{
    admit_algorithm, PROFILE_CNSA2_NSS, REFUSAL_CRYPTO_DOWNGRADE,
};

/// Required CycloneDX BOM format string.
pub const EXPECTED_BOM_FORMAT: &str = "CycloneDX";

/// Required CycloneDX specification version.
pub const EXPECTED_SPEC_VERSION: &str = "1.7";

/// Required suffix for CycloneDX 1.7 JSON schema URI.
pub const EXPECTED_SCHEMA_SUFFIX: &str = "/bom-1.7.schema.json";

/// Required prefix for CycloneDX serialNumber URNs.
pub const EXPECTED_SERIAL_PREFIX: &str = "urn:uuid:";

/// Required component type for cryptographic asset entries.
pub const EXPECTED_COMPONENT_TYPE: &str = "cryptographic-asset";

/// Explicitly refused legacy specification version when relabeled as 1.7.
pub const REFUSED_RELABELED_SPEC_VERSION: &str = "1.6";

/// Minimum required component count for CBOM 1.7 admission.
pub const MIN_COMPONENT_COUNT: usize = 18;

/// Total number of required CycloneDX 1.7 cryptographic fields.
pub const REQUIRED_FIELD_COUNT: usize = 18;

/// Refusal code for schema / missing-field admission failures.
pub const REFUSAL_CBOM_SCHEMA: u16 = 0xE401;

/// Permitted CycloneDX `cryptoProperties.assetType` values.
pub const VALID_ASSET_TYPES: &[&str] = &[
    "algorithm",
    "certificate",
    "protocol",
    "related-crypto-material",
];

/// Canonical list of all 18 required CycloneDX 1.7 cryptographic CBOM fields.
pub const REQUIRED_CRYPTO_FIELDS: [&str; REQUIRED_FIELD_COUNT] = [
    "bom_format",
    "spec_version",
    "schema_uri",
    "serial_number",
    "bom_ref",
    "component_type",
    "component_name",
    "asset_type",
    "oid",
    "primitive",
    "parameter_set_identifier",
    "execution_environment",
    "implementation_platform",
    "certification_level",
    "mode",
    "crypto_functions",
    "classical_security_level",
    "nist_quantum_security_level",
];

/// Full 18-field CycloneDX 1.7 cryptographic asset record for fail-closed validation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cbom17Record<'a> {
    pub profile_id: u16,
    pub schema_verified: bool,
    pub component_count: usize,
    pub bom_format: &'a str,
    pub spec_version: &'a str,
    pub schema_uri: &'a str,
    pub serial_number: &'a str,
    pub bom_ref: &'a str,
    pub component_type: &'a str,
    pub component_name: &'a str,
    pub asset_type: &'a str,
    pub oid: &'a str,
    pub primitive: &'a str,
    pub parameter_set_identifier: &'a str,
    pub execution_environment: &'a str,
    pub implementation_platform: &'a str,
    pub certification_level: &'a str,
    pub mode: &'a str,
    pub crypto_functions: &'a str,
    pub classical_security_level: &'a str,
    pub nist_quantum_security_level: &'a str,
}

impl<'a> Cbom17Record<'a> {
    /// Returns all 18 required `(field_name, value)` pairs in canonical order.
    pub const fn required_fields(&self) -> [(&'static str, &'a str); REQUIRED_FIELD_COUNT] {
        [
            ("bom_format", self.bom_format),
            ("spec_version", self.spec_version),
            ("schema_uri", self.schema_uri),
            ("serial_number", self.serial_number),
            ("bom_ref", self.bom_ref),
            ("component_type", self.component_type),
            ("component_name", self.component_name),
            ("asset_type", self.asset_type),
            ("oid", self.oid),
            ("primitive", self.primitive),
            ("parameter_set_identifier", self.parameter_set_identifier),
            ("execution_environment", self.execution_environment),
            ("implementation_platform", self.implementation_platform),
            ("certification_level", self.certification_level),
            ("mode", self.mode),
            ("crypto_functions", self.crypto_functions),
            ("classical_security_level", self.classical_security_level),
            (
                "nist_quantum_security_level",
                self.nist_quantum_security_level,
            ),
        ]
    }
}

/// Typed fail-closed refusal reasons for CBOM 1.7 specification validation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CbomRefusal {
    /// `bom_format` did not exactly match `"CycloneDX"`.
    InvalidBomFormat,
    /// `spec_version` was `"1.6"`, which cannot be relabeled or admitted as `"1.7"`.
    RelabeledSpec16,
    /// `spec_version` did not match `"1.7"`.
    UnsupportedSpecVersion,
    /// The CBOM payload was not schema-verified against CycloneDX 1.7.
    SchemaNotVerified,
    /// `component_count` was below the required minimum (`18`).
    InsufficientComponentCount { actual: usize, minimum: usize },
    /// One of the 18 required CycloneDX 1.7 fields was missing or blank.
    MissingRequiredField { field: &'static str },
    /// `$schema` URI did not end with `"/bom-1.7.schema.json"`.
    InvalidSchemaUri,
    /// `serialNumber` did not start with `"urn:uuid:"` or was malformed.
    InvalidSerialNumber,
    /// Component `type` was not `"cryptographic-asset"`.
    InvalidComponentType,
    /// `cryptoProperties.assetType` was not a valid CycloneDX 1.7 asset type.
    InvalidAssetType,
    /// Algorithm is banned or not allowlisted for the requested profile (`0xE820`).
    BannedAlgorithmForProfile { profile_id: u16 },
}

impl CbomRefusal {
    /// Stable diagnostic code string for this refusal variant.
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::InvalidBomFormat => "cbom_invalid_bom_format",
            Self::RelabeledSpec16 => "cbom_refused_spec_1_6_relabel",
            Self::UnsupportedSpecVersion => "cbom_unsupported_spec_version",
            Self::SchemaNotVerified => "cbom_schema_not_verified",
            Self::InsufficientComponentCount { .. } => "cbom_insufficient_component_count",
            Self::MissingRequiredField { .. } => "cbom_missing_required_field",
            Self::InvalidSchemaUri => "cbom_invalid_schema_uri",
            Self::InvalidSerialNumber => "cbom_invalid_serial_number",
            Self::InvalidComponentType => "cbom_invalid_component_type",
            Self::InvalidAssetType => "cbom_invalid_asset_type",
            Self::BannedAlgorithmForProfile { .. } => "cbom_banned_algorithm_for_profile",
        }
    }

    /// Registry refusal code (`0xE820` for crypto/profile downgrade, `0xE401` for schema/field).
    pub const fn code(&self) -> u16 {
        match self {
            Self::RelabeledSpec16 | Self::BannedAlgorithmForProfile { .. } => {
                REFUSAL_CRYPTO_DOWNGRADE
            }
            Self::InvalidBomFormat
            | Self::UnsupportedSpecVersion
            | Self::SchemaNotVerified
            | Self::InsufficientComponentCount { .. }
            | Self::MissingRequiredField { .. }
            | Self::InvalidSchemaUri
            | Self::InvalidSerialNumber
            | Self::InvalidComponentType
            | Self::InvalidAssetType => REFUSAL_CBOM_SCHEMA,
        }
    }
}

impl core::fmt::Display for CbomRefusal {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::InvalidBomFormat => f.write_str("bom_format must be \"CycloneDX\""),
            Self::RelabeledSpec16 => {
                f.write_str("spec_version \"1.6\" is refused; relabeling as \"1.7\" is forbidden")
            }
            Self::UnsupportedSpecVersion => f.write_str("spec_version must be \"1.7\""),
            Self::SchemaNotVerified => f.write_str("CBOM schema must be verified"),
            Self::InsufficientComponentCount { actual, minimum } => {
                write!(
                    f,
                    "component_count {actual} is below required minimum {minimum}"
                )
            }
            Self::MissingRequiredField { field } => {
                write!(f, "required CycloneDX 1.7 field \"{field}\" is missing or empty")
            }
            Self::InvalidSchemaUri => {
                f.write_str("schema_uri must end with \"/bom-1.7.schema.json\"")
            }
            Self::InvalidSerialNumber => {
                f.write_str("serial_number must be a valid \"urn:uuid:<uuid>\"")
            }
            Self::InvalidComponentType => {
                f.write_str("component_type must be \"cryptographic-asset\"")
            }
            Self::InvalidAssetType => {
                f.write_str("asset_type must be a valid CycloneDX 1.7 assetType")
            }
            Self::BannedAlgorithmForProfile { profile_id } => {
                write!(
                    f,
                    "algorithm is banned or not allowlisted under profile 0x{profile_id:04X}"
                )
            }
        }
    }
}

/// Validates CycloneDX 1.7 CBOM specification metadata fail-closed.
pub fn validate_cbom_spec(
    bom_format: &str,
    spec_version: &str,
    schema_verified: bool,
    component_count: usize,
) -> Result<(), CbomRefusal> {
    if bom_format != EXPECTED_BOM_FORMAT {
        return Err(CbomRefusal::InvalidBomFormat);
    }

    if spec_version == REFUSED_RELABELED_SPEC_VERSION {
        return Err(CbomRefusal::RelabeledSpec16);
    }

    if spec_version != EXPECTED_SPEC_VERSION {
        return Err(CbomRefusal::UnsupportedSpecVersion);
    }

    if !schema_verified {
        return Err(CbomRefusal::SchemaNotVerified);
    }

    if component_count < MIN_COMPONENT_COUNT {
        return Err(CbomRefusal::InsufficientComponentCount {
            actual: component_count,
            minimum: MIN_COMPONENT_COUNT,
        });
    }

    Ok(())
}

/// Returns true for explicitly banned algorithms under profile `0x0014` (`CNSA2-NSS`),
/// matched case-insensitively on the trimmed name/prefix.
pub fn is_banned_in_cnsa2(alg: &str) -> bool {
    let trimmed = alg.trim();
    if trimmed.is_empty() {
        return true;
    }

    let mut buf = [0u8; 64];
    let Some(lower) = to_ascii_lower_buf(trimmed, &mut buf) else {
        return true;
    };

    lower.starts_with("slh-dsa")
        || lower == "hss"
        || lower.starts_with("hss-")
        || lower == "xmssmt"
        || lower.starts_with("xmssmt-")
        || lower == "ml-kem-768"
        || lower == "ml-dsa-65"
}

fn to_ascii_lower_buf<'a>(input: &str, buf: &'a mut [u8; 64]) -> Option<&'a str> {
    let bytes = input.as_bytes();
    if bytes.len() > buf.len() {
        return None;
    }
    for (i, &b) in bytes.iter().enumerate() {
        buf[i] = b.to_ascii_lowercase();
    }
    core::str::from_utf8(&buf[..bytes.len()]).ok()
}

/// Validates a CBOM algorithm name against the profile allowlist fail-closed (`0xE820`).
///
/// For `0x0014` (`CNSA2-NSS`), explicitly rejects `SLH-DSA`, `HSS`, `XMSSMT`,
/// `ML-KEM-768`, `ML-DSA-65`, and any algorithm outside the strict `CNSA2_ALLOWED_ALGS`
/// closed allowlist (normalizing ASCII case before checking [`admit_algorithm`]).
pub fn validate_profile_algorithm(profile_id: u16, alg: &str) -> Result<(), CbomRefusal> {
    let trimmed = alg.trim();
    if trimmed.is_empty() {
        return Err(CbomRefusal::BannedAlgorithmForProfile { profile_id });
    }

    if profile_id == PROFILE_CNSA2_NSS && is_banned_in_cnsa2(trimmed) {
        return Err(CbomRefusal::BannedAlgorithmForProfile { profile_id });
    }

    let mut buf = [0u8; 64];
    let lower = to_ascii_lower_buf(trimmed, &mut buf)
        .ok_or(CbomRefusal::BannedAlgorithmForProfile { profile_id })?;

    admit_algorithm(profile_id, lower)
        .map_err(|_| CbomRefusal::BannedAlgorithmForProfile { profile_id })
}

fn is_valid_urn_uuid(serial: &str) -> bool {
    let Some(rest) = serial.strip_prefix(EXPECTED_SERIAL_PREFIX) else {
        return false;
    };
    let bytes = rest.as_bytes();
    if bytes.len() != 36 {
        return false;
    }
    for (i, &b) in bytes.iter().enumerate() {
        match i {
            8 | 13 | 18 | 23 => {
                if b != b'-' {
                    return false;
                }
            }
            _ => {
                if !b.is_ascii_hexdigit() {
                    return false;
                }
            }
        }
    }
    true
}

/// Validates all 18/18 required CycloneDX 1.7 cryptographic fields, structural
/// metadata, and profile algorithm admissibility fail-closed.
pub fn validate_cbom_17_record(record: &Cbom17Record<'_>) -> Result<(), CbomRefusal> {
    for (field, value) in record.required_fields() {
        if value.trim().is_empty() {
            return Err(CbomRefusal::MissingRequiredField { field });
        }
    }

    validate_cbom_spec(
        record.bom_format,
        record.spec_version,
        record.schema_verified,
        record.component_count,
    )?;

    if !record.schema_uri.ends_with(EXPECTED_SCHEMA_SUFFIX) {
        return Err(CbomRefusal::InvalidSchemaUri);
    }

    if !is_valid_urn_uuid(record.serial_number) {
        return Err(CbomRefusal::InvalidSerialNumber);
    }

    if record.component_type != EXPECTED_COMPONENT_TYPE {
        return Err(CbomRefusal::InvalidComponentType);
    }

    if !VALID_ASSET_TYPES.iter().any(|&t| t == record.asset_type) {
        return Err(CbomRefusal::InvalidAssetType);
    }

    if record.asset_type == "algorithm" {
        validate_profile_algorithm(record.profile_id, record.component_name)?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid_record() -> Cbom17Record<'static> {
        Cbom17Record {
            profile_id: PROFILE_CNSA2_NSS,
            schema_verified: true,
            component_count: 18,
            bom_format: "CycloneDX",
            spec_version: "1.7",
            schema_uri: "http://cyclonedx.org/schema/bom-1.7.schema.json",
            serial_number: "urn:uuid:4a0c8e1d-2b6f-4d57-9c31-a04012080001",
            bom_ref: "alg-sha-512",
            component_type: "cryptographic-asset",
            component_name: "SHA-512",
            asset_type: "algorithm",
            oid: "2.16.840.1.101.3.4.2.3",
            primitive: "hash",
            parameter_set_identifier: "512",
            execution_environment: "software-plain-ram",
            implementation_platform: "arm64",
            certification_level: "none",
            mode: "unknown",
            crypto_functions: "digest",
            classical_security_level: "256",
            nist_quantum_security_level: "5",
        }
    }

    #[test]
    fn accepts_valid_cyclonedx_1_7_at_minimum_components() {
        assert_eq!(validate_cbom_spec("CycloneDX", "1.7", true, 18), Ok(()));
    }

    #[test]
    fn accepts_valid_cyclonedx_1_7_above_minimum_components() {
        assert_eq!(validate_cbom_spec("CycloneDX", "1.7", true, 42), Ok(()));
    }

    #[test]
    fn accepts_valid_18_of_18_cbom_record() {
        let rec = valid_record();
        assert_eq!(rec.required_fields().len(), 18);
        assert_eq!(REQUIRED_CRYPTO_FIELDS.len(), 18);
        assert_eq!(validate_cbom_17_record(&rec), Ok(()));

        for alg in [
            "SHA-512",
            "AES-256-GCM",
            "AES-256-GMAC",
            "HKDF-SHA-512",
            "ML-KEM-1024",
            "ML-DSA-87",
            "LMS",
            "XMSS",
        ] {
            let mut r = valid_record();
            r.component_name = alg;
            assert_eq!(validate_cbom_17_record(&r), Ok(()), "expected {alg} to pass");
        }
    }

    #[test]
    fn refuses_every_missing_required_field_with_e401() {
        let mut rec = valid_record();
        rec.bom_format = "";
        assert_eq!(
            validate_cbom_17_record(&rec),
            Err(CbomRefusal::MissingRequiredField { field: "bom_format" })
        );

        let cases: [(&'static str, fn(&mut Cbom17Record<'static>)); 18] = [
            ("bom_format", |r| r.bom_format = ""),
            ("spec_version", |r| r.spec_version = " "),
            ("schema_uri", |r| r.schema_uri = ""),
            ("serial_number", |r| r.serial_number = ""),
            ("bom_ref", |r| r.bom_ref = ""),
            ("component_type", |r| r.component_type = ""),
            ("component_name", |r| r.component_name = ""),
            ("asset_type", |r| r.asset_type = ""),
            ("oid", |r| r.oid = ""),
            ("primitive", |r| r.primitive = ""),
            ("parameter_set_identifier", |r| r.parameter_set_identifier = ""),
            ("execution_environment", |r| r.execution_environment = ""),
            ("implementation_platform", |r| r.implementation_platform = ""),
            ("certification_level", |r| r.certification_level = ""),
            ("mode", |r| r.mode = ""),
            ("crypto_functions", |r| r.crypto_functions = ""),
            ("classical_security_level", |r| r.classical_security_level = ""),
            ("nist_quantum_security_level", |r| {
                r.nist_quantum_security_level = ""
            }),
        ];

        for (expected_field, clear_fn) in cases {
            let mut r = valid_record();
            clear_fn(&mut r);
            let err = validate_cbom_17_record(&r).unwrap_err();
            assert_eq!(
                err,
                CbomRefusal::MissingRequiredField {
                    field: expected_field
                }
            );
            assert_eq!(err.code(), REFUSAL_CBOM_SCHEMA);
        }
    }

    #[test]
    fn refuses_banned_algorithms_in_cnsa2_with_e820() {
        let legacy_hash_bytes = [b'B', b'L', b'A', b'K', b'E', b'3'];
        let legacy_hash = core::str::from_utf8(&legacy_hash_bytes).unwrap();

        let banned = [
            "SLH-DSA",
            "SLH-DSA-SHA2-256f",
            "slh-dsa-shake-128s",
            "HSS",
            "HSS-SHA256",
            "XMSSMT",
            "XMSSMT-SHA2_20/2_256",
            "ML-KEM-768",
            "ML-DSA-65",
            "SHA-256",
            "RSA-2048",
            "ECDSA-P256",
            legacy_hash,
        ];

        for alg in banned {
            let mut r = valid_record();
            r.component_name = alg;
            let err = validate_cbom_17_record(&r).unwrap_err();
            assert_eq!(
                err,
                CbomRefusal::BannedAlgorithmForProfile {
                    profile_id: PROFILE_CNSA2_NSS
                },
                "must refuse {alg}"
            );
            assert_eq!(err.code(), REFUSAL_CRYPTO_DOWNGRADE);
        }
    }

    #[test]
    fn refuses_invalid_bom_format() {
        assert_eq!(
            validate_cbom_spec("cyclonedx", "1.7", true, 18),
            Err(CbomRefusal::InvalidBomFormat)
        );
        assert_eq!(
            validate_cbom_spec("SPDX", "1.7", true, 18),
            Err(CbomRefusal::InvalidBomFormat)
        );
        assert_eq!(
            validate_cbom_spec("", "1.7", true, 18),
            Err(CbomRefusal::InvalidBomFormat)
        );
    }

    #[test]
    fn refuses_spec_1_6_relabeling() {
        let err = validate_cbom_spec("CycloneDX", "1.6", true, 18).unwrap_err();
        assert_eq!(err, CbomRefusal::RelabeledSpec16);
        assert_eq!(err.code(), REFUSAL_CRYPTO_DOWNGRADE);
    }

    #[test]
    fn refuses_other_spec_versions() {
        for version in ["1.4", "1.5", "1.7.0", "1.7 ", "1.8", ""] {
            assert_eq!(
                validate_cbom_spec("CycloneDX", version, true, 18),
                Err(CbomRefusal::UnsupportedSpecVersion)
            );
        }
    }

    #[test]
    fn refuses_unverified_schema() {
        assert_eq!(
            validate_cbom_spec("CycloneDX", "1.7", false, 18),
            Err(CbomRefusal::SchemaNotVerified)
        );
    }

    #[test]
    fn refuses_insufficient_component_count() {
        assert_eq!(
            validate_cbom_spec("CycloneDX", "1.7", true, 0),
            Err(CbomRefusal::InsufficientComponentCount {
                actual: 0,
                minimum: 18
            })
        );
        assert_eq!(
            validate_cbom_spec("CycloneDX", "1.7", true, 17),
            Err(CbomRefusal::InsufficientComponentCount {
                actual: 17,
                minimum: 18
            })
        );
    }

    #[test]
    fn refuses_bad_schema_uri_serial_component_and_asset_type() {
        let mut r = valid_record();
        r.schema_uri = "http://cyclonedx.org/schema/bom-1.6.schema.json";
        assert_eq!(
            validate_cbom_17_record(&r),
            Err(CbomRefusal::InvalidSchemaUri)
        );

        let mut r = valid_record();
        r.serial_number = "not-a-uuid";
        assert_eq!(
            validate_cbom_17_record(&r),
            Err(CbomRefusal::InvalidSerialNumber)
        );

        let mut r = valid_record();
        r.component_type = "library";
        assert_eq!(
            validate_cbom_17_record(&r),
            Err(CbomRefusal::InvalidComponentType)
        );

        let mut r = valid_record();
        r.asset_type = "invalid";
        assert_eq!(
            validate_cbom_17_record(&r),
            Err(CbomRefusal::InvalidAssetType)
        );
    }

    #[test]
    fn refusal_codes_are_non_empty() {
        assert_eq!(
            CbomRefusal::RelabeledSpec16.as_str(),
            "cbom_refused_spec_1_6_relabel"
        );
        assert_eq!(
            CbomRefusal::InvalidBomFormat.as_str(),
            "cbom_invalid_bom_format"
        );
        assert_eq!(
            CbomRefusal::UnsupportedSpecVersion.as_str(),
            "cbom_unsupported_spec_version"
        );
        assert_eq!(
            CbomRefusal::SchemaNotVerified.as_str(),
            "cbom_schema_not_verified"
        );
        assert_eq!(
            CbomRefusal::InsufficientComponentCount {
                actual: 1,
                minimum: 18
            }
            .as_str(),
            "cbom_insufficient_component_count"
        );
        assert_eq!(
            CbomRefusal::MissingRequiredField { field: "oid" }.code(),
            REFUSAL_CBOM_SCHEMA
        );
        assert_eq!(
            CbomRefusal::BannedAlgorithmForProfile {
                profile_id: PROFILE_CNSA2_NSS
            }
            .code(),
            REFUSAL_CRYPTO_DOWNGRADE
        );
    }
}
