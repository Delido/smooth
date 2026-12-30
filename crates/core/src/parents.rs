//! RunAsAdmin on the computer of a child: its service installs and updates programs, so that the child does not have to be an
//! administrator. Updates always go, and for something new it asks the parents. Here is only what is said between the two.
use crate::packages::{Do, Step};
use serde_json::{json, Value};

/// One line for the service. It has nothing to remove programs with.
pub fn question(what: Do, id: &str) -> Option<String> {
    let verb = match what {
        Do::Install => "InstallPackage",
        Do::Update => "UpdatePackages",
        Do::Remove => return None,
    };
    Some(json!({ "Verb": verb, "PackageId": id }).to_string())
}

#[derive(Clone, Debug, PartialEq)]
pub enum Reply {
    /// How far it is, or how it ended.
    Step(Step),
    /// It has nothing to do with it, so everything goes as it would without the service.
    Ourselves,
    /// Nobody has to be asked, as long as it is only for this user.
    OnlyForMe,
}
/// One line from the service. `None` when it makes no sense, as from a version that does not know the question.
pub fn reply(line: &str) -> Option<Reply> {
    let v: Value = serde_json::from_str(line).ok()?;
    let good = v["State"].as_str()? == "Approved";
    Some(match v["Decision"].as_str()? {
        "Asking" => Reply::Step(Step::Asking),
        "Installing" => Reply::Step(Step::Running),
        "UserScope" => Reply::OnlyForMe,
        "NotInstalled" | "Unavailable" => Reply::Ourselves,
        "Restart" if good => Reply::Step(Step::Restart),
        _ if good => Reply::Step(Step::Done),
        _ => Reply::Step(Step::Failed(v["Message"].as_str().unwrap_or_default().chars().take(200).collect())),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_asked() {
        let asked: Value = serde_json::from_str(&question(Do::Update, "Git.Git").unwrap()).unwrap();
        assert_eq!(asked, json!({ "Verb": "UpdatePackages", "PackageId": "Git.Git" }));
        assert!(question(Do::Install, "Git.Git").unwrap().contains("InstallPackage"));
        assert_eq!(question(Do::Remove, "Git.Git"), None);
    }
    #[test]
    fn what_it_answers() {
        let r = |state: &str, decision: &str| reply(&format!(r#"{{"State":"{state}","Message":"Nein.","Decision":"{decision}"}}"#)).unwrap();
        assert_eq!(r("Approved", "Asking"), Reply::Step(Step::Asking));
        assert_eq!(r("Approved", "Installing"), Reply::Step(Step::Running));
        assert_eq!(r("Approved", "Done"), Reply::Step(Step::Done));
        assert_eq!(r("Approved", "Restart"), Reply::Step(Step::Restart));
        assert_eq!(r("Approved", "UserScope"), Reply::OnlyForMe);
        assert_eq!(r("Denied", "NotInstalled"), Reply::Ourselves);
        assert_eq!(r("Error", "Unavailable"), Reply::Ourselves);
        for (state, decision) in [("Denied", "Server"), ("Error", "Failed"), ("Denied", "RateLimited"), ("Error", "")] {
            assert_eq!(r(state, decision), Reply::Step(Step::Failed("Nein.".into())));
        }
        for bad in ["", "{}", "null", "[1]", r#"{"State":1}"#] {
            assert_eq!(reply(bad), None, "{bad}");
        }
    }
}
