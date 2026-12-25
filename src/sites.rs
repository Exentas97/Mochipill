// some(true) on the start page of a site, some(false) deeper in it
pub fn site(title: &str, name: &str) -> Option<bool> {
    const BROWSERS: [&str; 8] = [
        "Google Chrome",
        "Brave",
        "Microsoft Edge",
        "Mozilla Firefox",
        "Opera",
        "Vivaldi",
        "Zen Browser",
        "Chromium",
    ];
    // edge hides a zero width space in its own name
    let title = title.replace('\u{200b}', "").replace(" \u{2014} ", " - ");
    let mut parts = title.rsplit(" - ");
    if !parts.next().is_some_and(|name| BROWSERS.contains(&name)) {
        return None;
    }
    let depth = if title.ends_with("Microsoft Edge") {
        2
    } else {
        1
    };
    let found = parts
        .by_ref()
        .take(depth)
        .any(|part| is_page_of(part, name));
    found.then(|| parts.next().is_none())
}

fn is_page_of(part: &str, name: &str) -> bool {
    let part = match part.split_once(") ") {
        Some((count, rest)) if count.starts_with('(') => rest,
        _ => part,
    };
    let rest = part.strip_prefix(name);
    rest.is_some_and(|rest| rest.is_empty() || rest.starts_with(" and "))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn youtube(title: &str) -> Option<bool> {
        site(title, "YouTube")
    }

    #[test]
    fn recognises_youtube_in_browser_titles() {
        for title in [
            "YouTube - Brave",
            "(3) YouTube - Google Chrome",
            "(3) A video - with dashes - YouTube - Google Chrome",
            "A video - YouTube \u{2014} Mozilla Firefox",
            "A video - YouTube and 4 more pages - Personal - Microsoft\u{200b} Edge",
            "A video - YouTube - Microsoft\u{200b} Edge",
        ] {
            assert!(youtube(title).is_some(), "{title}");
        }
    }

    #[test]
    fn tells_the_start_page_from_a_video() {
        assert_eq!(youtube("YouTube - Brave"), Some(true));
        assert_eq!(youtube("(3) YouTube - Google Chrome"), Some(true));
        assert_eq!(youtube("A video - YouTube - Brave"), Some(false));
        let edge = "YouTube and 4 more pages - Personal - Microsoft\u{200b} Edge";
        assert_eq!(youtube(edge), Some(true));
    }

    #[test]
    fn ignores_pages_that_only_mention_youtube() {
        for title in [
            "YouTube - Google Search - Google Chrome",
            "YouTube and its history - Wikipedia - Brave",
            "YouTube Music - Brave",
            "notes about YouTube - Notepad",
            "YouTube",
            "",
        ] {
            assert_eq!(youtube(title), None, "{title}");
        }
    }
}
