//! §433: include each prelude method in the nullable parity axes.

pub fn prelude_methods(interface: &str) -> Vec<&'static str> {
    let text = include_str!("../../../prelude/lang.d.ts");
    let suffix = if interface.ends_with("Constructor") {
        " "
    } else {
        "<"
    };
    let prefix = format!("declare interface {interface}{suffix}");
    let body = text
        .split(&prefix)
        .nth(1)
        .expect("prelude interface")
        .split_once('{')
        .expect("interface body")
        .1
        .split_once('}')
        .expect("interface end")
        .0;
    body.lines()
        .filter_map(|line| {
            let line = line.trim();
            // Indexed access, length, and iteration have corpus witnesses.
            if line.starts_with('[') || line.starts_with("readonly ") {
                return None;
            }
            let end = line.find(['<', '('])?;
            Some(&line[..end])
        })
        .collect()
}

pub fn include_prelude_methods(names: &mut Vec<&'static str>, interface: &str) {
    for name in prelude_methods(interface) {
        if !names.contains(&name) {
            names.push(name);
        }
    }
}
