Returns a reference to the value corresponding to a key which probably isn’t there.

This always returns the same result as [`get`](Self::get). In large collections of short strings or integers, it's faster
if the key isn't there, but slower if it is. So only use it if hardly any lookup finds something, for example when
checking all of your traffic against a block list.

The difference starts to matter at around 100,000 entries. In small collections, [`get`](Self::get) is at least as fast.

The key may be any borrowed form of the map’s key type.
