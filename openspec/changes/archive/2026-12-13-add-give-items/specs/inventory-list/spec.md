# Spec Delta

## MODIFIED Requirements

### Requirement: Listing format
Each line of the listing SHALL consist of six fields separated by tab characters, in this order:

1. the entry's UUID;
2. its type: `folder`, `object`, `clothing`, `bodypart`, `animation`, `sound`, `gesture`, `texture`, `notecard`, `script`, `landmark`, `callingcard`, `link` for a link to another item or folder, or `other`;
3. its attach or wear point: for an object, the name of the attachment point it is attached to now, or else of the point it was last attached to, or `-` when the inventory records none; for clothing and body parts, the kind (`shirt`, `pants`, `skin`, ...); `-` for every other type;
4. `attached` when the item is attached to the avatar now, `-` otherwise;
5. its path from the top of My Inventory, in the form "Naming an inventory item or folder" accepts, with a `/` at the end for a folder;
6. what the avatar may not do with the item: those of `nocopy`, `nomod` and `notransfer` that apply, in this order and separated by commas; `-` when the avatar may copy, modify and transfer it, and for a folder and a link; `?` when the grid's description of the item carries no permissions of its owner.

Attachment points SHALL be named as `avatar-outfit` ("Body-part names") names them. A tab, line feed, carriage return or backslash inside a name SHALL be written as `\t`, `\n`, `\r` and `\\`, and a `/` inside a name as `\/`. The lines SHALL be in the order of their paths. There SHALL be no header line. A link SHALL be listed with the link's own UUID and SHALL NOT be shown as attached.

#### Scenario: An attached object
- **WHEN** the object `Objects/Radio` is attached to the left hand, the avatar may copy, modify and transfer it, and the listing includes it
- **THEN** its line is its UUID, `object`, `Left Hand`, `attached`, `Objects/Radio` and `-`, separated by tabs

#### Scenario: An object that is not attached
- **WHEN** the object `Objects/Hat` was last attached to the skull and is not attached now
- **THEN** its line has `Skull` in the third field and `-` in the fourth

#### Scenario: Clothing
- **WHEN** the listing includes the shirt `Clothing/Blue shirt`
- **THEN** its line has `clothing` in the second field and `shirt` in the third

#### Scenario: A folder
- **WHEN** the listing includes the folder `Objects`
- **THEN** its line is the folder's UUID, `folder`, `-`, `-`, `Objects/` and `-`

#### Scenario: A slash in a name
- **WHEN** the folder `Objects` holds an item named `Radio/TV`
- **THEN** its path is printed as `Objects/Radio\/TV`, and giving that path to `attach` names the same item

#### Scenario: Order
- **WHEN** `Objects` holds `Radio` and the folder `Bot gear` holding `Antenna`
- **THEN** the lines come in the order `Objects/`, `Objects/Bot gear/`, `Objects/Bot gear/Antenna`, `Objects/Radio`

#### Scenario: An item that cannot be copied
- **WHEN** the listing includes the object `Objects/Hat`, which the avatar may modify and transfer and may not copy
- **THEN** its line has `nocopy` in the sixth field

#### Scenario: An item that can only be kept
- **WHEN** the listing includes the object `Objects/Collar`, which the avatar may neither copy, modify nor transfer
- **THEN** its line has `nocopy,nomod,notransfer` in the sixth field

#### Scenario: A link
- **WHEN** the listing includes a link to the no-copy object `Objects/Hat`
- **THEN** the link's line has `-` in the sixth field

#### Scenario: Description without permissions
- **WHEN** the grid describes an item without the permissions of its owner
- **THEN** the item's line has `?` in the sixth field
