Checks whether the set contains a value which probably isn’t there.

This always returns the same result as [`contains`](Self::contains). In large collections of short strings or integers, it's faster
if the value isn't there, but slower if it is. So only use it if hardly any lookup finds something, for example when
checking all of your traffic against a block list.

The difference starts to matter at around 100,000 entries. In small collections, [`contains`](Self::contains) is at least as fast.
