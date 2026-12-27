#define PW_ENABLE_DEPRECATED
// Bind the exported SDK methods, including their submission results.
#define PW_API_DEVICE_IMPL
#define PW_API_NODE_IMPL
#define PW_API_PORT_IMPL
#include <pipewire/pipewire.h>
#include <pipewire/impl-module.h>
#include <pipewire/extensions/client-node.h>
#include <pipewire/extensions/metadata.h>
#include <pipewire/extensions/profiler.h>
#include <pipewire/extensions/protocol-native.h>
#include <pipewire/extensions/session-manager.h>
