# Trace snapshot identity

Trace identifies a node by the tuple of `node.name`, `object.path`, `media.name`
and the node's own `application.name`. At least a name or path is required.
Each property retains its own field, so different tuples cannot collide due
to punctuation. The optional media and application names are included even
when a name and path are unique. Adding another stream does not rename an
existing key. Changing an identity property does change the key.

A port is keyed by its node key, direction, and `port.alias`, `object.path`
or `port.name` in that order. A link is keyed by its two port keys. Dump-local
IDs only resolve references. In particular `client.id` can provide an owner
label from the Client object, with no effect on identity.

If multiple nodes have the same tuple, Trace retains their node and port
observations under that key in the typed ambiguity map. Links touching those
nodes are also retained as ambiguous observations. They cannot be addressed
as ordinary ports or links. Identical observations retain their multiplicity.

## Patch plans

The planner evaluates a complete batch against a Trace snapshot. It emits
deduplicated removals first, then additions in stable-key order. Adding an
existing link is a no-op. Remove and add the same link in a batch to replace
its route parameters. Apply only to the snapshot used for planning. An
adapter must enforce the same precondition and apply the validated operations
in order.

Audio layouts use active Format positions when present, then the port's
declared positions or single channel. Equal layouts map by position. A mono
channel is duplicated to FL and FR. A stereo pair is averaged into mono
only with explicit downmix permission. Unknown layouts and unsupported
mappings are refused. MIDI and control use matching typed ports.

Every observed edge is treated as instantaneous. A validated plan can add
an edge with a positive explicit frame delay to the in-memory graph. Patch
returns a port-to-port cycle path on rejection. A deployment adapter must
provide the requested delay and the protection, metering and escape mute
described in the audio specification before enabling delayed feedback.
Ambiguous observed links contribute conservatively to cycle checks.

Trace recognizes Recall via `xyn.recall.capture` or the `xyn.recall` node
namespace. Source classification uses stream roles, device properties,
stable names and the adapter's `xyn.source.kind`. Sensitive classifications
take precedence. A direct Recall connection from a microphone, communication
stream or unclassified source requires consent bound to the full source key.
