// finds the processor and the case between all the sensors of a computer

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum On {
    Processor,
    Board,
    Other,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Probe {
    pub on: On,
    pub name: String,
    pub degrees: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Heat {
    pub processor: Option<f32>,
    pub case: Option<f32>,
}

// the first source that knows wins, so the number never hops between two of them
pub fn find(sources: impl IntoIterator<Item = Vec<Probe>>) -> Heat {
    let mut heat = Heat::default();
    for probes in sources {
        heat.processor = heat.processor.or_else(|| processor(&probes));
        heat.case = heat.case.or_else(|| case(&probes));
        if heat.processor.is_some() && heat.case.is_some() {
            break;
        }
    }
    heat
}

fn processor(probes: &[Probe]) -> Option<f32> {
    let known = probes
        .iter()
        .filter(|p| (5.0..=120.0).contains(&p.degrees))
        .filter_map(|p| Some((processor_rank(p.on, &p.name.to_lowercase())?, p.degrees)));
    // the hottest of the best kind
    let best = known.min_by(|a, b| a.0.cmp(&b.0).then(b.1.total_cmp(&a.1)));
    best.map(|(_, degrees)| degrees)
}

fn processor_rank(on: On, name: &str) -> Option<u8> {
    let has = |words: &[&str]| words.iter().any(|w| name.contains(w));
    match on {
        // how far it is from too hot, not how hot
        _ if has(&["distance", "tjmax", "graphics", "gpu"]) => None,
        On::Processor if has(&["ccd"]) => Some(2),
        On::Processor if has(&["package", "tctl", "tdie"]) => Some(0),
        On::Processor if name.starts_with("cpu") && !has(&["core", "socket"]) => Some(1),
        On::Processor if has(&["core"]) => Some(2),
        On::Board if matches!(name, "cpu" | "cpu temperature" | "cpu package") => Some(3),
        On::Processor | On::Board if has(&["cpu socket"]) => Some(4),
        _ => None,
    }
}

fn case(probes: &[Probe]) -> Option<f32> {
    let known = probes
        .iter()
        .filter(|p| p.on == On::Board && (5.0..=95.0).contains(&p.degrees))
        .filter_map(|p| Some((case_rank(&p.name.to_lowercase())?, p.degrees)));
    known.min_by_key(|(rank, _)| *rank).map(|(_, d)| d)
}

fn case_rank(name: &str) -> Option<u8> {
    let number = |c: char| c.is_ascii_digit() || c == '#' || c == ' ';
    let name = name.trim_end_matches(number);
    let name = name.strip_suffix(" temperature").unwrap_or(name);
    match name {
        "case" | "chassis" | "ambient" => Some(0),
        "system" | "systin" | "sys" => Some(1),
        "motherboard" | "mainboard" | "board" | "mb" => Some(2),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn probes(all: &[(On, &str, f32)]) -> Vec<Probe> {
        let probe = |&(on, name, degrees): &(On, &str, f32)| Probe {
            on,
            name: name.to_owned(),
            degrees,
        };
        all.iter().map(probe).collect()
    }

    fn both(all: &[(On, &str, f32)]) -> (Option<f32>, Option<f32>) {
        let heat = find([probes(all)]);
        (heat.processor, heat.case)
    }

    use On::{Board, Other, Processor};

    #[test]
    fn intel_and_amd_have_other_names_for_it() {
        let intel = [
            (Processor, "CPU Core #1", 58.0),
            (Processor, "CPU Core #1 Distance to TjMax", 42.0),
            (Processor, "CPU Package", 51.0),
            (Processor, "Core Max", 58.0),
        ];
        assert_eq!(both(&intel), (Some(51.0), None));
        assert_eq!(both(&intel[..2]), (Some(58.0), None));
        let amd = [
            (Processor, "CCD1 (Tdie)", 70.0),
            (Processor, "Core (Tctl/Tdie)", 63.0),
        ];
        assert_eq!(both(&amd), (Some(63.0), None));
        assert_eq!(both(&amd[..1]), (Some(70.0), None));
    }

    #[test]
    fn the_case_is_what_the_board_calls_system() {
        let msi = [
            (Board, "CPU", 47.0),
            (Board, "System", 42.5),
            (Board, "MOS", 44.0),
            (Board, "PCH", 50.0),
            (Board, "CPU Socket", 40.0),
            (Other, "GPU Core", 46.0),
        ];
        assert_eq!(both(&msi), (Some(47.0), Some(42.5)));
        assert_eq!(both(&[(Board, "SYSTIN", 33.0)]).1, Some(33.0));
        let two = [(Board, "System 1", 35.0), (Board, "System 2", 39.0)];
        assert_eq!(both(&two).1, Some(35.0));
        let named = [(Board, "Motherboard", 36.0), (Board, "Chassis", 31.0)];
        assert_eq!(both(&named).1, Some(31.0));
    }

    #[test]
    fn nonsense_is_left_out() {
        let broken = [
            (Processor, "CPU Package", 0.0),
            (Processor, "CPU Package", f32::NAN),
            (Board, "System", -55.0),
            (Board, "Temperature #1", 40.0),
            (Board, "System Agent", 40.0),
            (Other, "System", 40.0),
        ];
        assert_eq!(both(&broken), (None, None));
    }

    #[test]
    fn a_second_program_fills_in_what_the_first_does_not_know() {
        let first = probes(&[(Processor, "CPU Package", 50.0)]);
        let second = probes(&[(Processor, "CPU Package", 90.0), (Board, "System", 40.0)]);
        let heat = find([Vec::new(), first, second]);
        assert_eq!((heat.processor, heat.case), (Some(50.0), Some(40.0)));
    }
}
