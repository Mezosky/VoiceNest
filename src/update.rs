//! Qué versión es esta y cómo saber si GitHub tiene una más nueva.

/// A dónde redirige GitHub esta dirección dice cuál es el último release publicado.
pub const LATEST: &str = "https://github.com/Mezosky/VoiceNest/releases/latest";

/// La versión de esta compilación: la etiqueta del release si se compiló desde una, o la de Cargo.toml.
pub fn version() -> &'static str {
    option_env!("VOICENEST_VERSION").filter(|v| parse(v).is_some()).unwrap_or(env!("CARGO_PKG_VERSION"))
}

fn parse(version: &str) -> Option<[u32; 3]> {
    let mut parts = version.strip_prefix('v').unwrap_or(version).split('.');
    let numbers = [parts.next()?.parse().ok()?, parts.next()?.parse().ok()?, parts.next()?.parse().ok()?];
    parts.next().is_none().then_some(numbers)
}

/// La etiqueta del último release, si es más nueva que `current`. `redirect` es la dirección a la que
/// lleva [`LATEST`]; cualquier cosa que no sea `…/releases/tag/vX.Y.Z` se ignora.
pub fn newer(current: &str, redirect: &str) -> Option<String> {
    let tag = redirect.trim().strip_prefix("https://github.com/Mezosky/VoiceNest/releases/tag/")?;
    let found = parse(tag.strip_prefix('v')?)?;
    (found > parse(current)?).then(|| format!("v{}.{}.{}", found[0], found[1], found[2]))
}

/// De dónde se descarga el instalador de una etiqueta devuelta por [`newer`].
pub fn installer(tag: &str) -> String {
    format!("https://github.com/Mezosky/VoiceNest/releases/download/{tag}/VoiceNest-Setup-x64.exe")
}

#[cfg(test)]
mod tests {
    use super::*;
    const TAG: &str = "https://github.com/Mezosky/VoiceNest/releases/tag/";

    #[test]
    fn only_a_higher_release_counts_as_an_update() {
        assert_eq!(newer("0.1.0", &format!("{TAG}v0.1.1\r\n")).as_deref(), Some("v0.1.1"));
        assert_eq!(newer("0.9.9", &format!("{TAG}v0.10.0")).as_deref(), Some("v0.10.0"));
        assert_eq!(newer("0.1.1", &format!("{TAG}v0.1.1")), None);
        assert_eq!(newer("0.2.0", &format!("{TAG}v0.1.9")), None);
    }

    #[test]
    fn anything_that_is_not_a_release_of_this_repository_is_ignored() {
        // Sin releases, GitHub redirige a la lista; sin red, no hay respuesta.
        for redirect in ["", "https://github.com/Mezosky/VoiceNest/releases",
            "https://example.com/Mezosky/VoiceNest/releases/tag/v9.9.9", &format!("{TAG}v9.9.9/../x"),
            &format!("{TAG}v9.9"), &format!("{TAG}9.9.9"), &format!("{TAG}v1.2.3-beta")] {
            assert_eq!(newer("0.1.0", redirect), None, "{redirect}");
        }
    }

    #[test]
    fn this_build_has_a_version() { assert!(parse(version()).is_some()); }
}
