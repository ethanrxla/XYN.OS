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
