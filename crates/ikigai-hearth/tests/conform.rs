//! ikigai's own definition of a finished endpoint, over the ones this host adds.

mod common;

use common::Home;
use ikigai_conformance::{Fixture, Suite};
use ikigai_core::{Capability, Verb};
use ikigai_hearth::declare::{self, Homes};
use ikigai_hearth::host::Host;

const OWN: [&str; 4] = ["source", "caller", "route", "status"];

fn kernel(home: &Home) -> std::sync::Arc<ikigai_core::Kernel> {
    let declared = declare::read(&Homes {
        config: home.at("config"),
        data: home.at("data"),
        user: None,
    });
    let host = Host::new(&declared.unwrap()).unwrap();
    std::sync::Arc::clone(host.kernel("agent").unwrap())
}

#[test]
fn the_names_this_host_adds_conform() {
    let home = Home::new();
    home.files("notes", "urn:notes", "notes");
    home.grant("agent", &["urn:cap:fs:read:."], &["notes"]);
    let mut suite = Suite::new()
        .label("ikigai-hearth")
        .vocabulary(include_str!("../src/vocabulary.ttl"));
    for of in OWN {
        let id = format!("hearth-{of}");
        let scope = format!("urn:cap:hearth:read:{of}");
        let fixture =
            Fixture::new(&id, Verb::Source).capability(Capability::scoped([scope.clone()]));
        suite = suite.own(&id).live(&id).fixture(fixture);
    }
    let kernel = kernel(&home);
    suite
        .inherit(
            "file",
            "ikigai-fs's endpoint, which that crate's own suite checks",
        )
        .run_blocking(&kernel)
        .assert_clean();
}
