// SPDX-License-Identifier: MIT
//! Run only with a private test core providing the client, link and SPA node factories.

use pipewire::{
    constants::{CLIENT_NODE_FACTORY, LINK_FACTORY, SPA_NODE_FACTORY},
    context::ContextBox,
    loop_::{LoopBox, Timeout},
    node::Node,
    properties::properties,
    proxy::ProxyT,
    types::ObjectType,
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::{Duration, Instant},
};

#[test]
#[ignore = "requires PIPEWIREAO_TEST_REMOTE on a private SDK core"]
fn sdk_factories_and_bound_properties() {
    let remote = std::env::var("PIPEWIREAO_TEST_REMOTE").unwrap();
    assert!(!remote.is_empty());
    let event_loop = LoopBox::new(None).unwrap();
    let context = ContextBox::new(&event_loop, None).unwrap();
    let core = context
        .connect(Some(properties! { "remote.name" => remote.as_str() }))
        .unwrap();
    let registry = core.get_registry().unwrap();
    let factories = Rc::new(RefCell::new(Vec::new()));
    let seen = factories.clone();
    let _globals = registry
        .add_listener_local()
        .global(move |object| {
            if object.type_ == ObjectType::Factory {
                if let Some(props) = object.props {
                    if let (Some(name), Some(interface)) =
                        (props.get("factory.name"), props.get("factory.type.name"))
                    {
                        seen.borrow_mut()
                            .push((name.to_owned(), interface.to_owned()));
                    }
                }
            }
        })
        .register();

    let node = core
        .create_object::<Node>(
            SPA_NODE_FACTORY,
            &properties! {
                "factory.name" => "support.node.driver",
                "node.name" => "test.registry.retained",
            },
        )
        .unwrap();
    let proxy = node.upcast_ref();
    let id = proxy.id();
    let core_id = Rc::new(Cell::new(None));
    let core_properties = Rc::new(Cell::new(None));
    let bound = core_id.clone();
    let properties = core_properties.clone();
    let _core_listener = core
        .add_listener_local()
        .bound_id(move |local, global| {
            if local == id {
                bound.set(Some(global));
            }
        })
        .bound_properties(move |local, global, props| {
            if local == id
                && props.and_then(|p| p.get("node.name")) == Some("test.registry.retained")
            {
                properties.set(Some(global));
            }
        })
        .register();
    let proxy_id = Rc::new(Cell::new(None));
    let proxy_properties = Rc::new(Cell::new(None));
    let bound = proxy_id.clone();
    let properties = proxy_properties.clone();
    let _proxy_listener = proxy
        .add_listener_local()
        .bound(move |global| bound.set(Some(global)))
        .bound_properties(move |global, props| {
            if props.and_then(|p| p.get("node.name")) == Some("test.registry.retained") {
                properties.set(Some(global));
            }
        })
        .register();

    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline
        && [&core_id, &core_properties, &proxy_id, &proxy_properties]
            .iter()
            .any(|v| v.get().is_none())
    {
        assert!(event_loop.iterate(Timeout::Finite(Duration::from_millis(50))) >= 0);
    }
    let global = core_id.get().expect("missing bound ID");
    assert_eq!(proxy_id.get(), Some(global));
    assert_eq!(core_properties.get(), Some(global));
    assert_eq!(proxy_properties.get(), Some(global));
    for (name, interface) in [
        (CLIENT_NODE_FACTORY, ObjectType::ClientNode),
        (LINK_FACTORY, ObjectType::Link),
        (SPA_NODE_FACTORY, ObjectType::Node),
    ] {
        let seen = factories.borrow();
        let mut matches = seen.iter().filter(|(n, _)| n == name);
        assert_eq!(
            matches.next().map(|(_, s)| s.as_str()),
            Some(interface.to_str())
        );
        assert!(matches.next().is_none());
    }
}

#[test]
#[ignore = "requires a private core running the binding-device test fixture"]
fn device_commands() {
    use pipewire::device::Device;
    use spa::pod::{serialize::PodSerializer, Object, Pod, Property, Value};
    use spa::utils::SpaTypes;

    let remote = std::env::var("PIPEWIREAO_TEST_REMOTE").unwrap();
    assert!(!remote.is_empty());
    let event_loop = LoopBox::new(None).unwrap();
    let context = ContextBox::new(&event_loop, None).unwrap();
    let core = context
        .connect(Some(properties! { "remote.name" => remote.as_str() }))
        .unwrap();
    let registry = core.get_registry().unwrap();
    let device_global = Rc::new(RefCell::new(None));
    let found = device_global.clone();
    let _globals = registry
        .add_listener_local()
        .global(move |object| {
            if object.type_ == ObjectType::Device
                && object.props.and_then(|p| p.get("device.name")) == Some("test.binding.device")
            {
                *found.borrow_mut() = Some(object.to_owned());
            }
        })
        .register();
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline && device_global.borrow().is_none() {
        assert!(event_loop.iterate(Timeout::Finite(Duration::from_millis(50))) >= 0);
    }
    let mut target = device_global.take().expect("missing software device");
    let device = registry.bind::<Device, _>(&target).unwrap();
    assert_eq!(device.upcast_ref().get_type().1, 4);
    target.version = 3;
    let older = registry.bind::<Device, _>(&target).unwrap();
    let received = Rc::new(Cell::new(false));
    let done = received.clone();
    let _listener = device
        .add_listener_local()
        .info(move |info| {
            if info.props().and_then(|p| p.get("test.receipt")) == Some("rust") {
                done.set(true);
            }
        })
        .register();
    let encode = |kind: SpaTypes| {
        let command = Value::Object(Object {
            type_: kind.as_raw(),
            id: spa_sys::SPA_DEVICE_COMMAND_User,
            properties: vec![Property::new(
                spa_sys::SPA_PROP_device,
                Value::String("rust".into()),
            )],
        });
        PodSerializer::serialize(std::io::Cursor::new(Vec::new()), &command)
            .unwrap()
            .0
            .into_inner()
    };
    let bytes = encode(SpaTypes::CommandDevice);
    let command = Pod::from_bytes(&bytes).unwrap();
    assert!(older.send_command(command).is_err());
    assert!(device
        .send_command(Pod::from_bytes(&encode(SpaTypes::CommandNode)).unwrap())
        .is_err());
    device.send_command(command).unwrap();
    while Instant::now() < deadline && !received.get() {
        assert!(event_loop.iterate(Timeout::Finite(Duration::from_millis(50))) >= 0);
    }
    assert!(received.get(), "missing device command receipt");
}

#[test]
#[ignore = "run inside the Julia private-core enumeration fixture"]
fn enumeration_sequences() {
    use pipewire::port::Port;
    use spa::param::ParamType;
    let remote = std::env::var("PIPEWIREAO_TEST_REMOTE").unwrap();
    assert!(!remote.is_empty());
    let event_loop = LoopBox::new(None).unwrap();
    let context = ContextBox::new(&event_loop, None).unwrap();
    let core = context
        .connect(Some(properties! { "remote.name" => remote.as_str() }))
        .unwrap();
    let registry = core.get_registry().unwrap();
    let globals = Rc::new(RefCell::new(Vec::new()));
    let found = globals.clone();
    let _globals = registry
        .add_listener_local()
        .global(move |object| {
            if matches!(object.type_, ObjectType::Node | ObjectType::Port) {
                found.borrow_mut().push(object.to_owned());
            }
        })
        .register();

    let targets = || {
        let list = globals.borrow();
        let node = list.iter().find(|g| {
            g.type_ == ObjectType::Node
                && g.props.as_ref().and_then(|p| p.get("node.name"))
                    == Some("test.enumeration.sequence")
        })?;
        let id = node.id.to_string();
        let port = list.iter().find(|g| {
            g.type_ == ObjectType::Port
                && g.props.as_ref().and_then(|p| p.get("node.id")) == Some(id.as_str())
        })?;
        Some((node.to_owned(), port.to_owned()))
    };
    let deadline = Instant::now() + Duration::from_secs(5);
    let pump = || {
        assert!(
            Instant::now() < deadline,
            "timed out waiting for enumeration fixture"
        );
        assert!(event_loop.iterate(Timeout::Finite(Duration::from_millis(50))) >= 0);
    };
    let (node, port) = loop {
        if let Some(pair) = targets() {
            break pair;
        }
        pump();
    };
    assert!(matches!(
        registry.bind::<Node, _>(&port),
        Err(pipewire::Error::WrongProxyType)
    ));
    let node = registry.bind::<Node, _>(&node).unwrap();
    let port = registry.bind::<Port, _>(&port).unwrap();
    let records = Rc::new(RefCell::new(Vec::new()));
    let formats = Rc::new(RefCell::new(Vec::new()));
    let seen = records.clone();
    let _nodes = node
        .add_listener_local()
        .param(move |seq, id, _, _, pod| {
            if id == ParamType::Props && pod.is_some() {
                seen.borrow_mut().push(seq);
            }
        })
        .register();
    let seen = formats.clone();
    let _ports = port
        .add_listener_local()
        .param(move |seq, id, _, _, pod| {
            if id == ParamType::EnumFormat && pod.is_some() {
                seen.borrow_mut().push(seq);
            }
        })
        .register();
    let request = || {
        node.enum_params(123456, Some(ParamType::Props), 0, u32::MAX, None)
            .unwrap()
    };
    let (first, second) = (request(), request());
    let format = port
        .enum_params(123456, Some(ParamType::EnumFormat), 0, u32::MAX, None)
        .unwrap();
    assert_ne!(first, second);
    assert!(![first, second, format].contains(&123456));
    while records.borrow().len() < 6 || formats.borrow().is_empty() {
        pump();
    }
    for token in [first, second] {
        assert_eq!(records.borrow().iter().filter(|&&s| s == token).count(), 3);
    }
    assert!(formats.borrow().iter().all(|&s| s == format));
}
