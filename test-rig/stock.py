#!/usr/bin/env python3
"""Rig helper: stocks the bot account's inventory for the inventory commands.
Logs in as `Sit Bot` (so the bot has to be offline), makes the folder
`Bot gear` at the top of My Inventory and puts five items into it:

  Radio          an object: a box it rezzes at its feet and takes, with two
                 child prims, `Volume up`, whose script says `Volume up.`
                 for all to hear and `volume: up` to its owner when it is
                 touched, and `Case`
  Watch          another one, of one prim
  Dance          an animation: a copy of the library's `tpose2`
  Bell           a sound: OpenSim's own click sound, uploaded as a new asset
  Rig landmark   a landmark of where the helper stands in REGION

and prints what it made. Stands in for doing the same with a viewer. A
`Bot gear` folder from an earlier run is deleted first, so the items get new
UUIDs each time.

With `--give`, for the runs of `give`, a notecard `Rules` in the folder, and
two objects that `Rig Owner` gives the bot, which land in its `Objects`
folder:

  Rules          an empty notecard
  Objects/Hat    an object the avatar may modify and transfer, not copy
  Objects/Collar an object the avatar may copy, not modify or transfer

OpenSimulator puts the owner's mask of an object back together from the
base masks right after the owner changes it (AdjustChildPrimPermissions),
so an avatar cannot take a bit away from what it owns. The two objects get
their limits the way they do on a grid: `Rig Owner` sets the next owner's
permissions, takes each into a folder `Gifts` of its own and offers it to
the bot, and the simulator gives the bot a copy with those permissions at
once (InventoryTransferModule), whether or not the bot is online or answers.
A Hat or a Collar an earlier run left in the bot's `Objects` goes to the
Trash first. The run as `Rig Owner` is this script with `--gifts`, started
by the one with `--give` once `Sit Bot` has logged out.

Usage: stock.py [REGION] [--give]   (default: Target)"""
import hashlib, os, re, socket, struct, subprocess, sys, time, urllib.request, uuid
import xml.etree.ElementTree as ET

GIFTS = "--gifts" in sys.argv[1:]
FIRST, LAST, PASSWORD = ("Rig", "Owner", "rigowner") if GIFTS else ("Sit", "Bot", "secret")
BOT = uuid.UUID("7e570000-0000-4000-8000-0000000000b0")
GIFT_NAMES = ("Hat", "Collar")
LOGIN = "http://127.0.0.1:9000/"
WORDS = [word for word in sys.argv[1:] if not word.startswith("--")]
GIVE = "--give" in sys.argv[1:]
REGION = WORDS[0] if WORDS else "Target"
LIBRARY_OWNER = uuid.UUID("11111111-1111-0000-0000-000100bba000")
LIBRARY_ANIMATION = uuid.UUID("43534bdd-d00c-a9d1-874f-b83543352d54")  # library item tpose2
FOLDER = "Gifts" if GIFTS else "Bot gear"
SCRIPT = """default
{
    touch_start(integer count)
    {
        llSay(0, "Volume up.");
        llOwnerSay("volume: up");
    }
}
"""
SOUND_FILE = os.path.join(os.path.dirname(os.path.abspath(__file__)), "opensim/bin/assets/SoundsAssetSet/OSSndClick.ogg")


def member(n, v):
    return "<member><name>%s</name><value><string>%s</string></value></member>" % (n, v)


body = ("<?xml version=\"1.0\"?><methodCall><methodName>login_to_simulator</methodName><params><param><value><struct>"
        + member("first", FIRST) + member("last", LAST)
        + member("passwd", "$1$" + hashlib.md5(PASSWORD.encode()).hexdigest())
        + member("start", "uri:%s&amp;120&amp;120&amp;25" % REGION) + member("channel", "rig-stocker") + member("version", "0.1")
        + member("platform", "Lnx") + member("mac", "0" * 32) + member("id0", "0" * 32)
        + "<member><name>agree_to_tos</name><value><boolean>1</boolean></value></member>"
        + "<member><name>options</name><value><array><data><value><string>inventory-root</string></value></data></array></value></member>"
        + "</struct></value></param></params></methodCall>")
reply = urllib.request.urlopen(urllib.request.Request(LOGIN, body.encode(), {"Content-Type": "text/xml"})).read().decode()


def field(name):
    found = re.findall(r"<name>%s</name>\s*<value>\s*<(?:string|int|i4)>([^<]*)<" % name, reply)
    found = [v for v in found if not v.startswith("11111111-1111")]  # skip the library owner's nested agent_id
    if not found:
        sys.exit("login failed: " + reply[:400])
    return found[0]


root = re.search(r"<name>inventory-root</name>.*?<name>folder_id</name>\s*<value>\s*<string>([^<]*)<", reply, re.S)
if not root:
    sys.exit("the login reply has no inventory-root")
root = uuid.UUID(root.group(1))
agent, session = uuid.UUID(field("agent_id")).bytes, uuid.UUID(field("session_id")).bytes
code, peer = int(field("circuit_code")), (field("sim_ip"), int(field("sim_port")))
sock = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
sock.settimeout(0.5)
seq = 0


def send(mid, payload, reliable=True):
    global seq
    seq += 1
    sock.sendto(bytes([0x40 if reliable else 0]) + struct.pack(">IB", seq, 0) + mid + payload, peer)


def low(n):
    return b"\xff\xff" + struct.pack(">H", n)


def zdecode(d):
    out, i = bytearray(), 0
    while i < len(d):
        if d[i] == 0:
            out += bytes(d[i + 1]); i += 2
        else:
            out.append(d[i]); i += 1
    return bytes(out)


def receive():
    try:
        data, _ = sock.recvfrom(65536)
    except socket.timeout:
        return None, b""
    flags, rseq, extra = data[0], struct.unpack(">I", data[1:5])[0], data[5]
    payload = data[6 + extra:]
    if flags & 0x10:
        payload = payload[: -1 - 4 * payload[-1]]
    if flags & 0x80:
        payload = zdecode(payload)
    if flags & 0x40:
        send(b"\xff\xff\xff\xfb", bytes([1]) + struct.pack("<I", rseq), reliable=False)
    if payload[0] != 0xFF:
        return ("H", payload[0]), payload[1:]
    if payload[1] != 0xFF:
        return ("M", payload[1]), payload[2:]
    return ("L", struct.unpack(">H", payload[2:4])[0]), payload[4:]


def idle(seconds):
    """Keeps the circuit alive: acknowledges and answers pings."""
    deadline = time.time() + seconds
    while time.time() < deadline:
        mid, payload = receive()
        if mid == ("H", 1):
            send(b"\x02", payload[:1], reliable=False)


def text1(text):
    data = text.encode() + b"\0"
    return bytes([len(data)]) + data


send(low(3), struct.pack("<I", code) + session + agent)
send(low(249), agent + session + struct.pack("<I", code))
position, shaken, deadline = None, False, time.time() + 15
while time.time() < deadline and not (position and shaken):
    mid, payload = receive()
    if mid == ("L", 148):
        send(low(149), agent + session + bytes(4))
        shaken = True
    elif mid == ("L", 250):
        position = struct.unpack("<3f", payload[32:44])
if not (position and shaken):
    sys.exit("handshake failed")
idle(1)

# What is at the top of My Inventory, asked the way the bot asks: the seed
# capability gives the URL, and that gives the folders.
def post(url, llsd):
    request = urllib.request.Request(url, ("<llsd>%s</llsd>" % llsd).encode(), {"Content-Type": "application/llsd+xml"})
    return urllib.request.urlopen(request, timeout=20).read().decode()


caps = post(field("seed_capability"), "<array><string>FetchInventoryDescendents2</string></array>")
fetch = re.search(r"<key>FetchInventoryDescendents2</key>\s*<string>([^<]*)<", caps).group(1)
top = post(fetch, "<map><key>folders</key><array><map><key>folder_id</key><uuid>%s</uuid>"
                  "<key>owner_id</key><uuid>%s</uuid><key>sort_order</key><integer>0</integer>"
                  "<key>fetch_folders</key><boolean>1</boolean><key>fetch_items</key><boolean>0</boolean>"
                  "</map></array></map>" % (root, uuid.UUID(bytes=agent)))
def llsd(text):
    """An LLSD XML document as Python values: maps, arrays and strings."""
    def value(node):
        if node.tag == "map":
            children = list(node)
            return {children[n].text: value(children[n + 1]) for n in range(0, len(children), 2)}
        if node.tag == "array":
            return [value(child) for child in node]
        return node.text or ""
    return value(ET.fromstring(text)[0])


def items_of(folder_id):
    """The items of a folder of this avatar's, as LLSD maps."""
    reply = post(fetch, "<map><key>folders</key><array><map><key>folder_id</key><uuid>%s</uuid>"
                        "<key>owner_id</key><uuid>%s</uuid><key>sort_order</key><integer>0</integer>"
                        "<key>fetch_folders</key><boolean>0</boolean><key>fetch_items</key><boolean>1</boolean>"
                        "</map></array></map>" % (folder_id, uuid.UUID(bytes=agent)))
    return [item for listed in llsd(reply)["folders"] for item in listed.get("items", [])]


categories = re.findall(r"<map><key>category_id</key>.*?</map>", top, re.S)
category_id = lambda category: uuid.UUID(re.search(r"<key>category_id</key><uuid>([^<]*)<", category).group(1))
trash = [category_id(c) for c in categories if "<key>type_default</key><integer>14</integer>" in c]
for category in categories:
    if "<key>name</key><string>%s</string>" % FOLDER in category and trash:
        old = category_id(category)
        # MoveInventoryFolder (Low 275) into the Trash, then
        # RemoveInventoryFolder (Low 276): OpenSim deletes only from there.
        send(low(275), agent + session + bytes([0, 1]) + old.bytes + trash[0].bytes)
        idle(0.5)
        send(low(276), agent + session + bytes([1]) + old.bytes)
        print("removed the old %s/ (%s)" % (FOLDER, old))
if GIVE and trash:
    # MoveInventoryItem (Low 268) into the Trash: the gifts of an earlier run.
    for category in categories:
        if "<key>type_default</key><integer>6</integer>" in category:
            for item in items_of(category_id(category)):
                if item["name"] in GIFT_NAMES:
                    move = bytes([0]) + bytes([1]) + uuid.UUID(item["item_id"]).bytes + trash[0].bytes + text1("")
                    send(low(268), agent + session + move)
                    print("moved the old Objects/%s (%s) to the Trash" % (item["name"], item["item_id"]))
idle(1)

# CreateInventoryFolder (Low 273): an ordinary folder (type -1) at the top.
folder = uuid.uuid4()
send(low(273), agent + session + folder.bytes + root.bytes + struct.pack("<b", -1) + text1(FOLDER))
idle(1)

taken = set()


def leave(why):
    send(low(252), agent + session)
    time.sleep(1)
    sys.exit(why)


def rez(name, up):
    """Rezzes a small box at the avatar's feet, `up` metres higher, names
    it and returns its local id and UUID."""
    # ObjectAdd, as rezprim.py does it.
    where = struct.pack("<3f", position[0] + 2.0, position[1], position[2] - 0.5 + up)
    add = agent + session + bytes(16)
    add += bytes([9, 3]) + struct.pack("<I", 0)
    add += bytes([16, 1]) + struct.pack("<HH", 0, 0) + bytes([100, 100]) + bytes(9) + struct.pack("<HHH", 0, 0, 0)
    add += bytes([1]) + where + where + bytes(16) + bytes([0])
    add += struct.pack("<3f", 0.2, 0.2, 0.2) + bytes(12) + bytes([0])
    send(b"\xff\x01", add)
    prim, deadline = None, time.time() + 10
    while time.time() < deadline and prim is None:
        mid, payload = receive()
        # OwnerID is not in the update: the new prim is the first one
        # described after the request that was not taken before.
        if mid == ("H", 12) and payload[10] >= 1 and payload[36] == 9:
            found = struct.unpack("<I", payload[11:15])[0]
            prim = (found, uuid.UUID(bytes=payload[16:32])) if found not in taken else None
    if prim is None:
        leave("no ObjectUpdate for the new prim")
    taken.add(prim[0])
    # ObjectName (Low 107).
    send(low(107), agent + session + bytes([1]) + struct.pack("<I", prim[0]) + text1(name))
    idle(1)
    return prim


def upload_script():
    """Makes an inventory item of SCRIPT, as rezprim.py does: AssetUploadRequest
    (Low 333) with the source in the packet, then CreateInventoryItem (Low
    305) naming the same transaction. The item goes into the Trash, so that
    it is not among what the inventory commands list. Returns its id."""
    source, transaction = SCRIPT.encode(), uuid.uuid4()
    send(low(333), transaction.bytes + struct.pack("<b", 10) + bytes([0, 0]) + struct.pack("<H", len(source)) + source)
    uploaded, deadline = False, time.time() + 15
    while time.time() < deadline and not uploaded:
        mid, payload = receive()
        if mid == ("L", 334):  # AssetUploadComplete: UUID, Type, Success
            uploaded = bool(payload[17])
    if not uploaded:
        leave("the simulator did not take the script")
    into = trash[0] if trash else root
    create = struct.pack("<I", 7) + into.bytes + transaction.bytes + struct.pack("<I", 0x7FFFFFFF)
    create += struct.pack("<bb", 10, 10) + bytes([0]) + text1("Touch script") + text1("says Volume up.")
    send(low(305), agent + session + create)
    item, deadline = None, time.time() + 10
    while time.time() < deadline and item is None:
        mid, payload = receive()
        if mid == ("L", 267) and payload[33] >= 1:  # AgentID, SimApproved, TransactionID, count, ItemID
            item = uuid.UUID(bytes=payload[34:50])
    if item is None:
        leave("the simulator did not make the script item")
    return item


def put_script(prim, item):
    """RezScript (Low 304): the simulator copies the script item into the
    prim and starts it."""
    script_name, description = b"Touch script\0", b"\0"
    message = agent + session + bytes(16) + struct.pack("<I", prim[0]) + bytes([1])
    message += item.bytes + prim[1].bytes + agent + agent + bytes(16)
    message += struct.pack("<5I", *([0x7FFFFFFF] * 5)) + bytes([0]) + bytes(16)
    message += bytes([10, 10]) + struct.pack("<I", 0) + bytes([0]) + struct.pack("<i", 0)
    message += bytes([len(script_name)]) + script_name + bytes([len(description)]) + description
    message += struct.pack("<iI", 0, 0) + bytes([0])
    send(low(304), message)
    idle(5)  # compiling takes a moment


def make_object(name, parts=(), scripted=None, denied=0):
    """Rezzes a box named `name`, with a child prim for each of `parts`,
    the one named `scripted` holding the touch script, takes the bits of
    `denied` out of the next owner's mask, and takes it into the folder."""
    prim = rez(name, 0.0)
    if denied:
        # ObjectPermissions (Low 105): Override, then blocks of ObjectLocalID,
        # Field (16, the next owner's), Set (1 on, 0 off) and Mask. A new
        # prim's next owner may only move and transfer it: copy, modify and
        # transfer go on first, then the bits of `denied` off.
        change = bytes([0]) + bytes([2])
        change += struct.pack("<I", prim[0]) + bytes([16, 1]) + struct.pack("<I", 0x8000 | 0x4000 | 0x2000)
        change += struct.pack("<I", prim[0]) + bytes([16, 0]) + struct.pack("<I", denied)
        send(low(105), agent + session + change)
        idle(1)
    children = [rez(part, 0.3 * (n + 1)) for n, part in enumerate(parts)]
    if children:
        # ObjectLink (Low 115): the first prim named becomes the root.
        link = bytes([1 + len(children)]) + struct.pack("<I", prim[0]) + b"".join(struct.pack("<I", c[0]) for c in children)
        send(low(115), agent + session + link)
        idle(1)
    if scripted is not None:
        put_script(children[parts.index(scripted)], upload_script())
    # DeRezObject (Low 291) with destination 4: take into the agent's
    # inventory, into the folder named.
    derez = agent + session + bytes(16) + bytes([4]) + folder.bytes + uuid.uuid4().bytes + bytes([1, 0])
    send(low(291), derez + bytes([1]) + struct.pack("<I", prim[0]))
    idle(2)


if GIFTS:
    # The simulator turns transfer back on for a next owner without copy.
    make_object("Hat", denied=0x8000)
    make_object("Collar", denied=0x4000 | 0x2000)
    gifts = {item["name"]: item for item in items_of(folder)}
    for name in GIFT_NAMES:
        if name not in gifts:
            leave("%s did not reach %s/" % (name, FOLDER))
        # ImprovedInstantMessage (Low 254), dialog 4: an inventory offer, the
        # asset type (6, an object) and the item in the binary bucket.
        bucket = bytes([6]) + uuid.UUID(gifts[name]["item_id"]).bytes
        sender = (FIRST + " " + LAST).encode() + b"\0"
        im = agent + session + bytes([0]) + BOT.bytes + struct.pack("<I", 0) + bytes(16) + struct.pack("<3f", *position)
        im += bytes([0, 4]) + uuid.uuid4().bytes + struct.pack("<I", 0) + bytes([len(sender)]) + sender
        im += struct.pack("<H", len(name) + 1) + name.encode() + b"\0" + struct.pack("<H", len(bucket)) + bucket
        im += struct.pack("<I", 0) + bytes([0])
        send(low(254), im)
        idle(2)
    send(low(252), agent + session)
    time.sleep(1)
    print("gave Sit Bot Hat (next owner: no copy) and Collar (next owner: no modify, no transfer) from %s/ (%s)"
          % (FOLDER, folder))
    sys.exit(0)

make_object("Radio", ("Volume up", "Case"), "Volume up")
make_object("Watch")

# CopyInventoryItem (Low 269): the library's animation under a new name.
copy = bytes([1]) + struct.pack("<I", 1) + LIBRARY_OWNER.bytes + LIBRARY_ANIMATION.bytes + folder.bytes + text1("Dance")
send(low(269), agent + session + copy)
idle(1)

# AssetUploadRequest (Low 333) without data: the simulator asks for the
# sound with RequestXfer (Low 156) and takes it in SendXferPacket (High 18)
# pieces of 1000 bytes, the first with the total length in front and the
# last with the top bit set in its number, confirming each (High 19). Then
# CreateInventoryItem (Low 305) naming the same transaction: the new item
# gets the uploaded asset. Asset type 1 and inventory type 1 are a sound.
with open(SOUND_FILE, "rb") as file:
    sound = file.read()
transaction = uuid.uuid4()
send(low(333), transaction.bytes + struct.pack("<b", 1) + bytes([0, 0]) + struct.pack("<H", 0))
pieces = [sound[at:at + 1000] for at in range(0, len(sound), 1000)]
pieces[0] = struct.pack("<I", len(sound)) + pieces[0]
uploaded, deadline = False, time.time() + 15
while time.time() < deadline and not uploaded:
    mid, payload = receive()
    if mid == ("L", 156):  # RequestXfer: its id comes first
        xfer, number = payload[:8], 0
    elif mid == ("H", 19):  # ConfirmXferPacket: the next piece, please
        number = (struct.unpack("<I", payload[8:12])[0] & 0x7FFFFFFF) + 1
    elif mid == ("L", 334):  # AssetUploadComplete: UUID, Type, Success
        uploaded = bool(payload[17])
        continue
    else:
        continue
    if number < len(pieces):
        last = 0x80000000 if number == len(pieces) - 1 else 0
        piece = pieces[number]
        send(bytes([18]), xfer + struct.pack("<I", number | last) + struct.pack("<H", len(piece)) + piece)
if not uploaded:
    send(low(252), agent + session)
    time.sleep(1)
    sys.exit("the simulator did not take the sound")
perms = 0x7FFFFFFF
create = struct.pack("<I", 2) + folder.bytes + transaction.bytes + struct.pack("<I", perms)
create += struct.pack("<bb", 1, 1) + bytes([0]) + text1("Bell") + text1("clicks")
send(low(305), agent + session + create)
idle(2)

# CreateInventoryItem without a transaction, asset type 3 and inventory
# type 3: OpenSimulator makes a landmark of where the avatar stands
# (InventoryAccessModule.cs, GenerateLandmark).
create = struct.pack("<I", 3) + folder.bytes + bytes(16) + struct.pack("<I", perms)
create += struct.pack("<bb", 3, 3) + bytes([0]) + text1("Rig landmark") + text1("where stock.py stood")
send(low(305), agent + session + create)
idle(2)

if GIVE:
    # CreateInventoryItem without a transaction, asset and inventory type
    # 7: OpenSimulator gives a new notecard the empty notecard's asset
    # (InventoryAccessModule.cs, CreateNewInventoryItem).
    create = struct.pack("<I", 4) + folder.bytes + bytes(16) + struct.pack("<I", perms)
    create += struct.pack("<bb", 7, 7) + bytes([0]) + text1("Rules") + text1("the house rules")
    send(low(305), agent + session + create)
    idle(2)

send(low(252), agent + session)
time.sleep(1)
more = " and Rules" if GIVE else ""
print("stocked %s/ (%s) with Radio, Watch, Dance, Bell, Rig landmark%s, a landmark of %.0f, %.0f, %.0f in %s"
      % (FOLDER, folder, more, position[0], position[1], position[2], REGION), flush=True)
if GIVE:
    # A login as the owner right after the bot's logout may be refused for a
    # moment as "already logged in"; the second login is the other account.
    sys.exit(subprocess.call([sys.executable, os.path.abspath(__file__), REGION, "--gifts"]))
