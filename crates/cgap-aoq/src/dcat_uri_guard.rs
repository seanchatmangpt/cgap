//! Ontology URI and `DCAT = false` fail-closed guard.
//!
//! Zero-dependency, `no_std`-compatible module enforcing that ontology URIs:
//! - are non-empty,
//! - never reference DCAT (`w3.org/ns/dcat`, `dcat#`, `dcat:`) in any ASCII case,
//! - restrict HTTP(S) IRIs strictly to allowlisted public W3C (`prov`, `shacl`,
//!   `odrl`, `time`, `earl`) and `qudt` namespaces,
//! - otherwise use only `urn:oid:`, `urn:uuid:`, `ni:///sha-512;`, or `did:`
//!   with a non-empty identifier suffix.

use core::fmt;

/// Refusal reason returned by [`validate_ontology_uri`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DcatRefusal {
    /// The URI is empty or contains only whitespace.
    EmptyUri,
    /// The URI contains a forbidden DCAT marker (`w3.org/ns/dcat`, `dcat#`, or `dcat:`).
    ForbiddenDcat,
    /// The URI uses `http://` or `https://` outside the allowlisted public ontology namespaces.
    NonAllowlistedHttpIri,
    /// The URI does not use an allowlisted scheme or lacks a non-empty suffix.
    UnsupportedScheme,
}

impl DcatRefusal {
    /// Returns a stable static description of this refusal reason.
    #[inline]
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::EmptyUri => "ontology URI is empty",
            Self::ForbiddenDcat => "forbidden DCAT reference (DCAT = false invariant)",
            Self::NonAllowlistedHttpIri => "HTTP(S) IRI is not in the public ontology allowlist",
            Self::UnsupportedScheme => "unsupported or malformed ontology URI scheme",
        }
    }
}

impl fmt::Display for DcatRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

const FORBIDDEN_DCAT_MARKERS: [&str; 3] = ["w3.org/ns/dcat", "dcat#", "dcat:"];

const ALLOWLISTED_HTTP_PREFIXES: [&str; 22] = [
    // W3C PROV-O
    "http://www.w3.org/ns/prov#",
    "https://www.w3.org/ns/prov#",
    "http://www.w3.org/ns/prov/",
    "https://www.w3.org/ns/prov/",
    // W3C SHACL
    "http://www.w3.org/ns/shacl#",
    "https://www.w3.org/ns/shacl#",
    "http://www.w3.org/ns/shacl/",
    "https://www.w3.org/ns/shacl/",
    // W3C ODRL
    "http://www.w3.org/ns/odrl/2/",
    "https://www.w3.org/ns/odrl/2/",
    "http://www.w3.org/ns/odrl#",
    "https://www.w3.org/ns/odrl#",
    // W3C OWL-Time
    "http://www.w3.org/2006/time#",
    "https://www.w3.org/2006/time#",
    "http://www.w3.org/ns/time#",
    "https://www.w3.org/ns/time#",
    // W3C EARL
    "http://www.w3.org/ns/earl#",
    "https://www.w3.org/ns/earl#",
    "http://www.w3.org/ns/earl/",
    "https://www.w3.org/ns/earl/",
    // QUDT
    "http://qudt.org/",
    "https://qudt.org/",
];

const ALLOWLISTED_NON_HTTP_SCHEMES: [&str; 4] = [
    "urn:oid:",
    "urn:uuid:",
    "ni:///sha-512;",
    "did:",
];

#[inline]
fn starts_with_ignore_ascii_case(haystack: &str, prefix: &str) -> bool {
    let hb = haystack.as_bytes();
    let pb = prefix.as_bytes();
    if hb.len() < pb.len() {
        return false;
    }
    hb[..pb.len()]
        .iter()
        .zip(pb.iter())
        .all(|(a, b)| a.to_ascii_lowercase() == b.to_ascii_lowercase())
}

#[inline]
fn contains_ignore_ascii_case(haystack: &str, needle: &str) -> bool {
    let hb = haystack.as_bytes();
    let nb = needle.as_bytes();
    if nb.is_empty() {
        return true;
    }
    if hb.len() < nb.len() {
        return false;
    }
    hb.windows(nb.len()).any(|window| {
        window
            .iter()
            .zip(nb.iter())
            .all(|(a, b)| a.to_ascii_lowercase() == b.to_ascii_lowercase())
    })
}

/// Validates an ontology URI against the `DCAT = false` and public-ontology
/// allowlist rules.
///
/// Rejects:
/// - Empty or whitespace-only strings ([`DcatRefusal::EmptyUri`]),
/// - Any ASCII-case-insensitive occurrence of `w3.org/ns/dcat`, `dcat#`, or
///   `dcat:` ([`DcatRefusal::ForbiddenDcat`]),
/// - Any `http://` or `https://` IRI outside the allowlisted W3C (`prov`,
///   `shacl`, `odrl`, `time`, `earl`) and `qudt` namespaces
///   ([`DcatRefusal::NonAllowlistedHttpIri`]),
/// - Any other scheme not in `urn:oid:`, `urn:uuid:`, `ni:///sha-512;`, or
///   `did:` with a non-empty suffix ([`DcatRefusal::UnsupportedScheme`]).
pub fn validate_ontology_uri(uri: &str) -> Result<(), DcatRefusal> {
    let trimmed = uri.trim();
    if trimmed.is_empty() {
        return Err(DcatRefusal::EmptyUri);
    }

    for marker in FORBIDDEN_DCAT_MARKERS {
        if contains_ignore_ascii_case(trimmed, marker) {
            return Err(DcatRefusal::ForbiddenDcat);
        }
    }

    if starts_with_ignore_ascii_case(trimmed, "http://")
        || starts_with_ignore_ascii_case(trimmed, "https://")
    {
        if ALLOWLISTED_HTTP_PREFIXES
            .iter()
            .any(|prefix| starts_with_ignore_ascii_case(trimmed, prefix))
        {
            return Ok(());
        }
        return Err(DcatRefusal::NonAllowlistedHttpIri);
    }

    for scheme in ALLOWLISTED_NON_HTTP_SCHEMES {
        if starts_with_ignore_ascii_case(trimmed, scheme) && trimmed.len() > scheme.len() {
            return Ok(());
        }
    }

    Err(DcatRefusal::UnsupportedScheme)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_empty_and_whitespace() {
        assert_eq!(validate_ontology_uri(""), Err(DcatRefusal::EmptyUri));
        assert_eq!(validate_ontology_uri("   \t\n "), Err(DcatRefusal::EmptyUri));
    }

    #[test]
    fn rejects_dcat_case_insensitive() {
        let cases = [
            "http://www.w3.org/ns/dcat#Dataset",
            "HTTPS://WWW.W3.ORG/NS/DCAT#Catalog",
            "http://example.org/custom/dcat#Distribution",
            "http://example.org/custom/DCAT#DataService",
            "dcat:Dataset",
            "DCAT:Catalog",
            "urn:oid:1.2.3#dcat:bad",
        ];
        for uri in cases {
            assert_eq!(
                validate_ontology_uri(uri),
                Err(DcatRefusal::ForbiddenDcat),
                "expected ForbiddenDcat for {uri}"
            );
        }
    }

    #[test]
    fn rejects_non_allowlisted_http_iris() {
        let cases = [
            "http://example.org/ontology#Foo",
            "https://internal.corp/ns/schema#Bar",
            "http://qudt.org.evil.example/vocab/unit/M",
            "https://www.w3.org/ns/org#Organization",
            "http://www.w3.org/2000/01/rdf-schema#Class",
        ];
        for uri in cases {
            assert_eq!(
                validate_ontology_uri(uri),
                Err(DcatRefusal::NonAllowlistedHttpIri),
                "expected NonAllowlistedHttpIri for {uri}"
            );
        }
    }

    #[test]
    fn allows_w3c_and_qudt_namespaces() {
        let cases = [
            "http://www.w3.org/ns/prov#Entity",
            "https://www.w3.org/ns/prov#Activity",
            "http://www.w3.org/ns/shacl#NodeShape",
            "https://www.w3.org/ns/shacl#ValidationReport",
            "http://www.w3.org/ns/odrl/2/Policy",
            "https://www.w3.org/ns/odrl/2/Permission",
            "http://www.w3.org/2006/time#Instant",
            "https://www.w3.org/ns/time#Interval",
            "http://www.w3.org/ns/earl#Assertion",
            "https://www.w3.org/ns/earl#TestResult",
            "http://qudt.org/vocab/unit/M",
            "https://qudt.org/schema/qudt/Quantity",
        ];
        for uri in cases {
            assert_eq!(validate_ontology_uri(uri), Ok(()), "expected Ok for {uri}");
        }
    }

    #[test]
    fn allows_non_http_sanctioned_schemes() {
        let cases = [
            "urn:oid:1.2.840.113549.1.1.1",
            "urn:uuid:550e8400-e29b-41d4-a716-446655440000",
            "ni:///sha-512;abcdef0123456789",
            "did:key:z6MkhaXgBZDvotDkL5257faiztiGiC2QtKLGpbnnEGta2doK",
        ];
        for uri in cases {
            assert_eq!(validate_ontology_uri(uri), Ok(()), "expected Ok for {uri}");
        }
    }

    #[test]
    fn rejects_unsupported_or_empty_suffix_schemes() {
        let cases = [
            "ftp://www.w3.org/ns/prov#Entity",
            "file:///etc/passwd",
            "urn:oid:",
            "urn:uuid:",
            "ni:///sha-512;",
            "did:",
            "ni:///sha-256;abcdef",
        ];
        for uri in cases {
            assert_eq!(
                validate_ontology_uri(uri),
                Err(DcatRefusal::UnsupportedScheme),
                "expected UnsupportedScheme for {uri}"
            );
        }
    }
}
