use crate::features::heat::{On, Probe};
use crate::platform::system::{folders, number, read};

const CHIPS: &str = "/sys/class/hwmon";
const PROCESSORS: [&str; 5] = ["coretemp", "k10temp", "zenpower", "cpu_thermal", "k8temp"];
const OTHERS: [&str; 8] = [
    "amdgpu",
    "nouveau",
    "radeon",
    "i915",
    "xe",
    "nvme",
    "drivetemp",
    "acpitz",
];

// the kernel knows all of it, no other program needed
pub fn sources() -> impl Iterator<Item = Vec<Probe>> {
    std::iter::once_with(|| {
        let mut found = Vec::new();
        for folder in folders(CHIPS) {
            let chip = read(folder.join("name")).unwrap_or_default();
            let on = match chip.as_str() {
                chip if PROCESSORS.contains(&chip) => On::Processor,
                chip if OTHERS.contains(&chip) => On::Other,
                _ => On::Board,
            };
            for i in 1..=32 {
                let of = |end: &str| folder.join(format!("temp{i}_{end}"));
                let Some(thousandths) = number(of("input")) else {
                    continue;
                };
                let label = read(of("label")).map(|label| match label {
                    // how the driver for intel calls it
                    label if label.starts_with("Package") => "CPU Package".to_owned(),
                    label => label,
                });
                let unnamed = if on == On::Processor { "CPU" } else { "" };
                found.push(Probe {
                    on,
                    name: label.unwrap_or_else(|| unnamed.to_owned()),
                    degrees: (thousandths / 1000.0) as f32,
                });
            }
        }
        found
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::heat;

    #[test]
    fn asking_this_computer_is_fine() {
        println!("{:?}", heat::find(sources()));
    }
}
