//! Strings that mark a function as a third-party library or the engine's
//! own framework, rather than gameplay. Same shape as `map::area::RULES`:
//! a substring, checked case-insensitively, first match wins. A function
//! classified here never came from an anchor or the call graph, so there is
//! nothing to overrule; extend the table when a whole vendor keeps landing
//! in `unsorted` instead.

/// '(substring, area)'. Named third-party SDKs are `library`; the client's
/// own non-gameplay framework (AZ reflection, Lumberyard/CryEngine legacy,
/// `EBus`) is `engine`.
const RULES: &[(&str, &str)] = &[
    // AWS SDK (the client ships the C++ SDK for telemetry and entitlements).
    ("aws::", "library"),
    ("aws_", "library"),
    ("amazon::", "library"),
    // PhysX
    ("physx", "library"),
    ("nvidia::", "library"),
    ("px_", "library"),
    // Wwise / audio
    ("ak::", "library"),
    ("akaudio", "library"),
    ("wwise", "library"),
    // zlib
    ("zlib", "library"),
    ("inflate", "library"),
    ("deflate", "library"),
    // Lua
    ("lua_", "library"),
    ("lua.c", "library"),
    ("luaconf", "library"),
    // OpenSSL
    ("openssl", "library"),
    ("ssl_", "library"),
    ("evp_", "library"),
    ("x509", "library"),
    // D3D / DXGI
    ("d3d12", "library"),
    ("dxgi", "library"),
    ("directx", "library"),
    // STL / MSVC CRT internals
    ("std::_", "library"),
    ("_mtx_", "library"),
    ("msvcp", "library"),
    ("vcruntime", "library"),
    // Steam / EOS platform SDKs
    ("steam_api", "library"),
    ("eos_", "library"),
    ("eossdk", "library"),
    // The client's own engine framework, not a vendor and not gameplay.
    ("az::reflect", "engine"),
    ("azcore", "engine"),
    ("azstd", "engine"),
    ("ebus", "engine"),
    ("cryengine", "engine"),
    ("legacyterrain", "engine"),
];

/// The library or engine area a string's first matching rule names, and
/// which string matched, so a caller can keep it as the classification's
/// reason without a second pass over the same list.
pub(crate) fn classify(strings: &[String]) -> Option<(&'static str, &str)> {
    strings.iter().find_map(|string| {
        let lower = string.to_ascii_lowercase();
        RULES
            .iter()
            .find(|(needle, _)| lower.contains(needle))
            .map(|(_, area)| (*area, string.as_str()))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_rule_names_library_or_engine() {
        for (needle, area) in RULES {
            assert!(!needle.is_empty());
            assert!(
                *area == "library" || *area == "engine",
                "{area} from {needle}"
            );
        }
    }

    #[test]
    fn classifies_known_vendor_and_engine_strings() {
        assert_eq!(
            classify(&["PhysXCharacterController".to_owned()]).map(|(area, _)| area),
            Some("library")
        );
        assert_eq!(
            classify(&["AZStd::vector overflow".to_owned()]).map(|(area, _)| area),
            Some("engine")
        );
        assert_eq!(classify(&["CombatComponent".to_owned()]), None);
    }
}
