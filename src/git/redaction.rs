pub fn redact(input: &str) -> String {
    let mut result = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(scheme) = rest.find("://") {
        let split = scheme + 3;
        result.push_str(&rest[..split]);
        rest = &rest[split..];
        let host_end = rest
            .find(|c: char| c == '/' || c.is_whitespace())
            .unwrap_or(rest.len());
        if let Some(at) = rest[..host_end].rfind('@') {
            result.push_str("[redacted]@");
            rest = &rest[at + 1..];
        }
    }
    result.push_str(rest);
    result
        .lines()
        .map(|line| {
            let lower = line.to_ascii_lowercase();
            if lower.contains("authorization:")
                || lower.contains("password=")
                || lower.contains("access_token=")
                || lower.contains("token=")
                || lower.contains("proxy-authorization:")
                || lower.contains("private-token:")
                || lower.contains("x-auth-token:")
                || lower.contains("bearer ")
            {
                "[redacted credential]"
            } else {
                line
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}
