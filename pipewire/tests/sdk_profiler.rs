// SPDX-License-Identifier: MIT
//! Only run against an isolated SDK core with the profiler and SPA node factory.
use pipewire::{
    constants::SPA_NODE_FACTORY,
    context::ContextRc,
    local_module::LocalModule,
    loop_::{LoopRc, Timeout},
    node::Node,
    profiler::Profiler,
    properties::properties,
    types::ObjectType,
};
use spa::utils::SpaTypes;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::{Duration, Instant},
};

#[test]
#[ignore = "requires PIPEWIREAO_TEST_REMOTE on a private SDK core"]
fn sdk_profiler_rebind() {
    let remote = std::env::var("PIPEWIREAO_TEST_REMOTE").unwrap();
    assert!(!remote.is_empty());
    let event_loop = LoopRc::new(None).unwrap();
    let context = ContextRc::new(&event_loop, None).unwrap();
    let _module = LocalModule::load(&context, c"libpipewire-module-profiler", None, None).unwrap();
    let core = context
        .connect(Some(properties! { "remote.name" => remote.as_str() }))
        .unwrap();
    #[cfg(feature = "v1_1_0")]
    let stream = pipewire::stream::StreamBox::new(
        &core,
        "clock.test",
        properties! { "node.name" => "test.clock" },
    )
    .unwrap();
    #[cfg(feature = "v1_1_0")]
    let start = stream.nsec();

    let registry = core.get_registry().unwrap();
    let global = Rc::new(RefCell::new(None));
    let seen = global.clone();
    let _globals = registry
        .add_listener_local()
        .global(move |object| {
            if object.type_ == ObjectType::Profiler {
                seen.replace(Some(object.to_owned()));
            }
        })
        .register();
    let wait = |done: &dyn Fn() -> bool| {
        let deadline = Instant::now() + Duration::from_secs(5);
        while !done() {
            assert!(Instant::now() < deadline, "timed out waiting for profiler");
            assert!(event_loop.iterate(Timeout::Finite(Duration::from_millis(30))) >= 0);
        }
    };
    wait(&|| global.borrow().is_some());
    let object = global.take().unwrap();
    let _driver = core
        .create_object::<Node>(
            SPA_NODE_FACTORY,
            &properties! {
                "factory.name" => "support.node.driver",
                "node.name" => "test.profiler",
                "node.always-process" => "true",
            },
        )
        .unwrap();

    for _ in 0..2 {
        let profiler = registry.bind::<Profiler, _>(&object).unwrap();
        assert!(profiler.add_listener_local().register().is_err());
        let records = Rc::new(Cell::new(0));
        let seen = records.clone();
        let listener = profiler
            .add_listener_local()
            .profile(move |batch| {
                if let Ok(batch) = batch.as_struct() {
                    let count = batch
                        .fields()
                        .filter(|pod| {
                            pod.as_object()
                                .is_ok_and(|obj| obj.type_() == SpaTypes::ObjectProfiler)
                        })
                        .count();
                    seen.set(seen.get() + count);
                }
            })
            .register()
            .unwrap();
        wait(&|| records.get() >= 3);
        drop(listener);
        let detached = records.get();
        // A second listener proves that batches still arrive on this proxy.
        let next = Rc::new(Cell::new(false));
        let active = next.clone();
        let _second = profiler
            .add_listener_local()
            .profile(move |_| active.set(true))
            .register()
            .unwrap();
        wait(&|| next.get());
        assert_eq!(records.get(), detached);
    }
    #[cfg(feature = "v1_1_0")]
    assert!(start > 0 && stream.nsec() > start);
}
