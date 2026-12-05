//! The machine a build targets: x86-64, and AArch64 from roadmap 8 on (ADR 0119).

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Target {
    #[default]
    X86_64,
    Aarch64,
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

    pub fn name(self) -> &'static str {
        match self {
            Target::X86_64 => "x86_64",
            Target::Aarch64 => "aarch64",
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
    }
}
