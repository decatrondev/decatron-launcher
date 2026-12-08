//! Reglas de Mojang: deciden si una biblioteca o un argumento aplica a este equipo.
//! Sin reglas, aplica. Con reglas, empieza sin aplicar y gana la última regla que coincide.

use crate::model::{Action, OsRule, Rule};
use crate::platform::{compare_dotted, Platform};
use std::collections::BTreeSet;

/// Funciones del arranque que activan argumentos opcionales (por ejemplo «has_custom_resolution»).
#[derive(Clone, Debug, Default)]
pub struct Features(BTreeSet<String>);

impl Features {
    pub fn none() -> Self {
        Self::default()
    }
    pub fn with(mut self, name: &str) -> Self {
        self.0.insert(name.to_string());
        self
    }
    pub fn has(&self, name: &str) -> bool {
        self.0.contains(name)
    }
}

pub fn allowed(rules: &[Rule], p: &Platform, f: &Features) -> bool {
    if rules.is_empty() {
        return true;
    }
    let mut ok = false;
    for r in rules {
        if matches(r, p, f) {
            ok = r.action == Action::Allow;
        }
    }
    ok
}

fn matches(r: &Rule, p: &Platform, f: &Features) -> bool {
    if let Some(os) = &r.os {
        if !os_matches(os, p) {
            return false;
        }
    }
    if let Some(feats) = &r.features {
        if feats.iter().any(|(k, v)| f.has(k) != *v) {
            return false;
        }
    }
    true
}

fn os_matches(os: &OsRule, p: &Platform) -> bool {
    if let Some(name) = &os.name {
        if name != p.mojang_os() {
            return false;
        }
    }
    if let Some(arch) = &os.arch {
        if !p.arch_matches(arch) {
            return false;
        }
    }
    if let Some(re) = &os.version {
        // Una expresión inválida no coincide nunca (mejor no aplicar que aplicar a ciegas).
        match regex::Regex::new(re) {
            Ok(re) if re.is_match(&p.os_version) => {}
            _ => return false,
        }
    }
    if let Some(range) = &os.version_range {
        if p.os_version.is_empty() {
            return false;
        }
        if let Some(min) = &range.min {
            if compare_dotted(&p.os_version, min).is_lt() {
                return false;
            }
        }
        if let Some(max) = &range.max {
            if !compare_dotted(&p.os_version, max).is_lt() {
                return false;
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::{Arch, Os};

    fn rules(json: &str) -> Vec<Rule> {
        serde_json::from_str(json).unwrap()
    }
    fn pc(os: Os, arch: Arch, v: &str) -> Platform {
        Platform { os, arch, os_version: v.into() }
    }

    #[test]
    fn no_rules_means_allowed() {
        assert!(allowed(&[], &pc(Os::Linux, Arch::X64, ""), &Features::none()));
    }

    #[test]
    fn last_matching_rule_wins() {
        let r = rules(r#"[{"action":"allow"},{"action":"disallow","os":{"name":"osx"}}]"#);
        assert!(allowed(&r, &pc(Os::Linux, Arch::X64, ""), &Features::none()));
        assert!(!allowed(&r, &pc(Os::Macos, Arch::X64, ""), &Features::none()));
    }

    #[test]
    fn only_allow_for_other_os_is_not_allowed() {
        let r = rules(r#"[{"action":"allow","os":{"name":"osx"}}]"#);
        assert!(!allowed(&r, &pc(Os::Windows, Arch::X64, ""), &Features::none()));
    }

    #[test]
    fn arch_x86_is_only_32_bits() {
        let r = rules(r#"[{"action":"allow","os":{"arch":"x86"}}]"#);
        assert!(!allowed(&r, &pc(Os::Windows, Arch::X64, ""), &Features::none()));
        assert!(allowed(&r, &pc(Os::Windows, Arch::X86, ""), &Features::none()));
    }

    #[test]
    fn version_regex_and_range() {
        let re = rules(r#"[{"action":"allow"},{"action":"disallow","os":{"name":"osx","version":"^10\\.5\\.\\d$"}}]"#);
        assert!(!allowed(&re, &pc(Os::Macos, Arch::X64, "10.5.8"), &Features::none()));
        assert!(allowed(&re, &pc(Os::Macos, Arch::X64, "10.15.7"), &Features::none()));

        let min = rules(r#"[{"action":"allow","os":{"name":"windows","versionRange":{"min":"10.0.17134"}}}]"#);
        let max = rules(r#"[{"action":"allow","os":{"name":"windows","versionRange":{"max":"10.0.17134"}}}]"#);
        let new = pc(Os::Windows, Arch::X64, "10.0.19045");
        let old = pc(Os::Windows, Arch::X64, "10.0.10240");
        let edge = pc(Os::Windows, Arch::X64, "10.0.17134");
        assert!(allowed(&min, &new, &Features::none()) && !allowed(&max, &new, &Features::none()));
        assert!(!allowed(&min, &old, &Features::none()) && allowed(&max, &old, &Features::none()));
        // En el borde aplica una sola de las dos: min incluido, max excluido.
        assert!(allowed(&min, &edge, &Features::none()) && !allowed(&max, &edge, &Features::none()));
    }

    #[test]
    fn features_must_match() {
        let r = rules(r#"[{"action":"allow","features":{"has_custom_resolution":true}}]"#);
        let p = pc(Os::Linux, Arch::X64, "");
        assert!(!allowed(&r, &p, &Features::none()));
        assert!(allowed(&r, &p, &Features::none().with("has_custom_resolution")));
    }
}
