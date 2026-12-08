//! El equipo donde corre el launcher, con los nombres que usa Mojang en sus archivos.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Os {
    Windows,
    Linux,
    Macos,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arch {
    X64,
    X86,
    Arm64,
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Platform {
    pub os: Os,
    pub arch: Arch,
    /// Versión del sistema («10.0.19045» en Windows). Vacía si no se sabe.
    pub os_version: String,
}

impl Platform {
    /// El equipo actual. La versión del sistema la pone quien llama (leerla no es una regla pura).
    pub fn current(os_version: impl Into<String>) -> Self {
        let os = if cfg!(target_os = "windows") {
            Os::Windows
        } else if cfg!(target_os = "macos") {
            Os::Macos
        } else {
            Os::Linux
        };
        let arch = if cfg!(target_arch = "x86_64") {
            Arch::X64
        } else if cfg!(target_arch = "x86") {
            Arch::X86
        } else if cfg!(target_arch = "aarch64") {
            Arch::Arm64
        } else {
            Arch::Other
        };
        Platform { os, arch, os_version: os_version.into() }
    }

    /// Nombre del sistema en las reglas de Mojang.
    pub fn mojang_os(&self) -> &'static str {
        match self.os {
            Os::Windows => "windows",
            Os::Linux => "linux",
            Os::Macos => "osx",
        }
    }

    /// ¿Coincide el «arch» de una regla con este equipo? Mojang solo usa «x86» (32 bits).
    pub fn arch_matches(&self, rule_arch: &str) -> bool {
        match self.arch {
            Arch::X86 => rule_arch == "x86",
            Arch::X64 => matches!(rule_arch, "x86_64" | "amd64"),
            Arch::Arm64 => matches!(rule_arch, "arm64" | "aarch64"),
            Arch::Other => false,
        }
    }

    /// «32» o «64», para el `${arch}` de las bibliotecas nativas antiguas.
    pub fn arch_bits(&self) -> &'static str {
        if self.arch == Arch::X86 {
            "32"
        } else {
            "64"
        }
    }

    /// Clave del equipo en la lista de Java de Mojang. `None`: Mojang no publica Java para este equipo.
    pub fn java_platform(&self) -> Option<&'static str> {
        match (self.os, self.arch) {
            (Os::Windows, Arch::X64) => Some("windows-x64"),
            (Os::Windows, Arch::X86) => Some("windows-x86"),
            (Os::Windows, Arch::Arm64) => Some("windows-arm64"),
            (Os::Linux, Arch::X64) => Some("linux"),
            (Os::Linux, Arch::X86) => Some("linux-i386"),
            (Os::Macos, Arch::X64) => Some("mac-os"),
            (Os::Macos, Arch::Arm64) => Some("mac-os-arm64"),
            _ => None,
        }
    }

    pub fn classpath_separator(&self) -> &'static str {
        if self.os == Os::Windows {
            ";"
        } else {
            ":"
        }
    }
}

/// Compara versiones con puntos («10.0.17134» contra «10.0.19045»). Cada parte vale por su número inicial;
/// lo que falta cuenta como 0.
pub fn compare_dotted(a: &str, b: &str) -> std::cmp::Ordering {
    let parse = |s: &str| -> Vec<u64> {
        s.split('.')
            .map(|p| p.chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse().unwrap_or(0))
            .collect()
    };
    let (x, y) = (parse(a), parse(b));
    for i in 0..x.len().max(y.len()) {
        let o = x.get(i).unwrap_or(&0).cmp(y.get(i).unwrap_or(&0));
        if o.is_ne() {
            return o;
        }
    }
    std::cmp::Ordering::Equal
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cmp::Ordering::*;

    #[test]
    fn dotted_versions() {
        assert_eq!(compare_dotted("10.0.19045", "10.0.17134"), Greater);
        assert_eq!(compare_dotted("10.0.10240", "10.0.17134"), Less);
        assert_eq!(compare_dotted("10.0", "10.0.0"), Equal);
        assert_eq!(compare_dotted("", "1"), Less);
    }

    #[test]
    fn java_platforms() {
        let p = |os, arch| Platform { os, arch, os_version: String::new() };
        assert_eq!(p(Os::Linux, Arch::X64).java_platform(), Some("linux"));
        assert_eq!(p(Os::Windows, Arch::X64).java_platform(), Some("windows-x64"));
        assert_eq!(p(Os::Linux, Arch::Arm64).java_platform(), None);
    }
}
