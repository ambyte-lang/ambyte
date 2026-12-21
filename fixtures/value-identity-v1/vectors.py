import hashlib
def head(major, n):
    if n < 24: return bytes([major<<5|n])
    if n < 256: return bytes([major<<5|24, n])
    if n < 65536: return bytes([major<<5|25]) + n.to_bytes(2,'big')
    return bytes([major<<5|26]) + n.to_bytes(4,'big')
def enc(v):
    if isinstance(v, str): b=v.encode(); return head(3,len(b))+b
    if isinstance(v, bytes): return head(2,len(v))+v
    if isinstance(v, bool): raise
    if isinstance(v, int): return head(0,v) if v>=0 else head(1,-1-v)
    if isinstance(v, list): return head(4,len(v))+b''.join(enc(x) for x in v)
def stored(ty, payload, links, encoding="edict.canonical-cbor/v1"):
    return [encoding, ty, payload, [[t,d] for t,d in links]]
def digest(val, domain="ambyte.value-identity/v1"):
    return hashlib.sha256(b'\x83'+enc("edict.digest/v1")+enc(domain)+enc(val)).digest()
leaf = stored("rope.Leaf","hi",[])
d_leaf = digest(leaf)
print("LEAF", d_leaf.hex(), enc(leaf).hex())
print("LEAF_TYPE_TEXT", digest(stored("rope.Text","hi",[])).hex())
print("LEAF_V2", digest(leaf,"ambyte.value-identity/v2").hex())
print("LEAF_OTHER_DOMAIN", digest(leaf,"ambyte.other/v1").hex())
print("LEAF_ENC", digest(stored("rope.Leaf","hi",[],"edict.canonical-cbor/v2")).hex())
node = stored("rope.Node",2,[("rope.Leaf",d_leaf)])
print("NODE", digest(node).hex())
print("NODE_LINKTYPE", digest(stored("rope.Node",2,[("rope.Text",d_leaf)])).hex())
