//! General remediation guidance, used when a finding brings none.

pub fn general(cwe: &str, cve: &str) -> &'static str {
    if !cve.is_empty() {
        return "Update the affected component to a version its vendor lists as fixed for this CVE. Until then, \
                restrict access to it and apply the vendor's workaround.";
    }
    let number: String = cwe.chars().skip_while(|c| !c.is_ascii_digit()).take_while(char::is_ascii_digit).collect();
    match number.as_str() {
        "22" | "23" | "35" | "36" | "73" => {
            "Resolve paths to their canonical form and check that they stay inside the intended directory. Prefer identifiers over file names in requests."
        }
        "77" | "78" | "88" => {
            "Avoid the shell. Call the program directly with an argument list and accept only known-good values."
        }
        "79" | "80" => {
            "Encode output for the context it appears in, use a template engine that escapes by default, and add a Content-Security-Policy."
        }
        "89" | "564" | "943" => {
            "Use parameterized queries everywhere, and give the database account only the rights it needs."
        }
        "94" | "95" | "1336" => {
            "Never evaluate user input as code or as a template. Use fixed templates and pass input as data."
        }
        "200" | "209" | "497" | "532" | "538" | "548" => {
            "Remove the exposed information, return generic error messages, and rotate any secret that was visible."
        }
        "284" | "285" | "639" | "862" | "863" => {
            "Check on the server, for every request, that the signed-in user may access the specific object."
        }
        "287" | "306" | "307" | "521" | "798" | "1392" => {
            "Require strong authentication, remove default and hard-coded credentials, rotate exposed ones, and limit login attempts."
        }
        "295" | "319" | "326" | "327" | "328" => {
            "Use current TLS with certificate validation, and replace weak algorithms with modern ones."
        }
        "352" => "Require an unpredictable token on state-changing requests and set SameSite on session cookies.",
        "434" => {
            "Allow only the needed file types, check the content, store uploads outside the web root, and generate the file names."
        }
        "502" => "Do not deserialize untrusted data into objects. Use a plain data format with a schema.",
        "601" => "Redirect only to a fixed list of destinations.",
        "611" => "Turn off external entities and DTD processing in the XML parser.",
        "693" | "1021" | "16" => {
            "Set the missing security headers and compare the configuration with the vendor's hardening guide."
        }
        "918" => {
            "Allow outgoing requests only to a fixed list of hosts, and block internal and metadata addresses after DNS resolution."
        }
        _ => {
            "Restrict access to the affected component, fix the root cause that the evidence shows, and test again to confirm."
        }
    }
}
