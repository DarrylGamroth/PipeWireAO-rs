use std::fmt;

// Macro generating the ObjectType enum
macro_rules! object_type {
    ($( ($x:ident, $interface:ident, $version:ident) ),*) => {
        // Preserve the SDK's spelling in the mapping and use constants as match patterns.
        $(
            #[allow(non_upper_case_globals)]
            const $interface: &str = crate::constants::sdk_str(pw_sys::$interface);
        )*

        #[derive(Debug, Eq, PartialEq, Clone)]
        pub enum ObjectType {
            $($x,)*
            Other(String),
        }

        impl ObjectType {
            #[allow(non_upper_case_globals)]
            pub(crate) fn from_str(s: &str) -> ObjectType {
                match s {
                    $(
                    $interface => ObjectType::$x,
                    )*
                    s => ObjectType::Other(s.to_string()),
                }
            }

            pub fn to_str(&self) -> &str {
                match self {
                    $(
                        ObjectType::$x => $interface,
                    )*
                    ObjectType::Other(s) => s,
                }
            }

            pub(crate) fn client_version(&self) -> u32 {
                match self {
                    $(
                        ObjectType::$x => $crate::sys::$version,
                    )*
                    ObjectType::Other(_) => panic!("Invalid object type"),
                }
            }
        }

        #[cfg(test)]
        #[test]
        fn object_types_round_trip() {
            $(
                assert_eq!(ObjectType::from_str($interface), ObjectType::$x);
                assert_eq!(ObjectType::$x.to_str(), $interface);
                assert_eq!(ObjectType::$x.client_version(), pw_sys::$version);
            )*
        }

        impl fmt::Display for ObjectType {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "{}", self.to_str())
            }
        }
    };
}

object_type![
    // Variant, SDK interface name and API version
    (Client, PW_TYPE_INTERFACE_Client, PW_VERSION_CLIENT),
    (
        ClientEndpoint,
        PW_TYPE_INTERFACE_ClientEndpoint,
        PW_VERSION_CLIENT_ENDPOINT
    ),
    (
        ClientNode,
        PW_TYPE_INTERFACE_ClientNode,
        PW_VERSION_CLIENT_NODE
    ),
    (
        ClientSession,
        PW_TYPE_INTERFACE_ClientSession,
        PW_VERSION_CLIENT_SESSION
    ),
    (Core, PW_TYPE_INTERFACE_Core, PW_VERSION_CORE),
    (Device, PW_TYPE_INTERFACE_Device, PW_VERSION_DEVICE),
    (Endpoint, PW_TYPE_INTERFACE_Endpoint, PW_VERSION_ENDPOINT),
    (
        EndpointLink,
        PW_TYPE_INTERFACE_EndpointLink,
        PW_VERSION_ENDPOINT_LINK
    ),
    (
        EndpointStream,
        PW_TYPE_INTERFACE_EndpointStream,
        PW_VERSION_ENDPOINT_STREAM
    ),
    (Factory, PW_TYPE_INTERFACE_Factory, PW_VERSION_FACTORY),
    (Link, PW_TYPE_INTERFACE_Link, PW_VERSION_LINK),
    (Metadata, PW_TYPE_INTERFACE_Metadata, PW_VERSION_METADATA),
    (Module, PW_TYPE_INTERFACE_Module, PW_VERSION_MODULE),
    (Node, PW_TYPE_INTERFACE_Node, PW_VERSION_NODE),
    (Port, PW_TYPE_INTERFACE_Port, PW_VERSION_PORT),
    (Profiler, PW_TYPE_INTERFACE_Profiler, PW_VERSION_PROFILER),
    (Registry, PW_TYPE_INTERFACE_Registry, PW_VERSION_REGISTRY),
    (Session, PW_TYPE_INTERFACE_Session, PW_VERSION_SESSION)
];
