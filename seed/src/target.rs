//! The machine a build targets: x86-64, AArch64 from roadmap 8 on (ADR 0119), and WebAssembly for programs in a browser, in the seed only (ADR 0158).

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Target {
    #[default]
    X86_64,
    Aarch64,
    Wasm32,
}

impl Target {
    /// Reads a target as the manifest's `[kernel] target` and `--target` name it.
    pub fn parse(name: &str) -> Result<Target, String> {
        match name {
            "x86_64" => Ok(Target::X86_64),
            "aarch64" => Ok(Target::Aarch64),
            _ => Err(format!("unknown target '{}'; use x86_64 or aarch64", name)),
        }
    }

    /// Reads the `--target` of the seed's commands, which also take `wasm32` for a program.
    pub fn parse_cli(name: &str) -> Result<Target, String> {
        match name {
            "wasm32" => Ok(Target::Wasm32),
            "x86_64" | "aarch64" => Target::parse(name),
            _ => Err(format!("unknown target '{}'; use x86_64, aarch64 or wasm32", name)),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Target::X86_64 => "x86_64",
            Target::Aarch64 => "aarch64",
            Target::Wasm32 => "wasm32",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_the_two_targets_and_refuses_others() {
        assert_eq!(Target::parse("x86_64"), Ok(Target::X86_64));
        assert_eq!(Target::parse("aarch64"), Ok(Target::Aarch64));
        assert_eq!(Target::parse("arm64").err().as_deref(), Some("unknown target 'arm64'; use x86_64 or aarch64"));
        assert_eq!(Target::default().name(), "x86_64");
        assert_eq!(Target::parse("wasm32").err().as_deref(), Some("unknown target 'wasm32'; use x86_64 or aarch64"), "a manifest builds no wasm32 image");
        assert_eq!(Target::parse_cli("wasm32"), Ok(Target::Wasm32));
        assert_eq!(Target::parse_cli("aarch64"), Ok(Target::Aarch64));
        assert_eq!(Target::parse_cli("wasm64").err().as_deref(), Some("unknown target 'wasm64'; use x86_64, aarch64 or wasm32"));
        assert_eq!(Target::Wasm32.name(), "wasm32");
    }
}
