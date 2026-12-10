## MODIFIED Requirements

### Requirement: Restoring attachments after a login
While the config option `restore_attachments` is on, which it is unless the config says otherwise, the bot SHALL make sure after every login that the objects listed in the avatar's Current Outfit folder are attached. Once per login, when the avatar first enters a region after that login, the bot SHALL read the links in the Current Outfit folder, so that it can tell when the simulator has shown every object they point to (see `bot-events`, "Attachments restored event"). The first time the avatar has been in one region for 20 seconds after that login, the bot SHALL compare the folder with the avatar and SHALL ask the simulator to attach every object a link points to that the simulator does not show on the avatar at that moment: each to the point the inventory records for it, without taking anything off. A change of region before the comparison is made SHALL start the 20 seconds anew, since the new simulator has yet to show what is attached; it SHALL NOT read the folder again.

The bot SHALL do this only where the simulator offers the outfit service; elsewhere, and with `restore_attachments = false`, it SHALL do nothing of it and ask the grid nothing. It SHALL NOT take off anything, whether the folder lists it or not. It SHALL leave alone links to anything but objects and links whose item the inventory does not have. It SHALL NOT add a link for an object it attaches this way. It SHALL NOT repeat the comparison in the same login: not after a teleport, and not when an object it asked for does not arrive.

The bot SHALL write to its operator log one line for every object it asks the simulator to attach this way, naming the item, one line when the simulator shows it on the avatar, naming the point, and one line when the simulator has not shown it within 30 seconds. When the folder cannot be read it SHALL write one line with the reason, restore nothing in this login, and try again only after the next login. A restore SHALL NOT delay the bot's simulator traffic, SHALL NOT change the bot's placement mode, and SHALL NOT keep a command given meanwhile from being carried out.

#### Scenario: An attachment the simulator dropped
- **WHEN** the Current Outfit folder has links to `Radio` and `Hat`, the simulator shows only `Hat` on the avatar after a login, and 20 seconds have passed since the avatar entered the region
- **THEN** the bot asks the simulator to attach `Radio`, the log names `Radio` as being restored, and once the simulator shows it `rslbot ctl inventory -a` lists `Radio` and `Hat`

#### Scenario: Nothing is missing
- **WHEN** everything the Current Outfit folder lists is on the avatar 20 seconds after the region was entered
- **THEN** the bot sends the simulator no attach request

#### Scenario: Worn but not listed
- **WHEN** the simulator shows `Watch` on the avatar and the Current Outfit folder has no link to it
- **THEN** `Watch` stays attached and the folder is left as it is

#### Scenario: Switched off
- **WHEN** the config has `restore_attachments = false` and the simulator does not show an object the Current Outfit folder lists
- **THEN** the bot asks the grid nothing about the folder and attaches nothing

#### Scenario: Grid without the outfit service
- **WHEN** the bot logs in to an OpenSimulator grid whose simulator offers no outfit service
- **THEN** the bot asks the grid nothing about the folder and attaches nothing

#### Scenario: Clothing links
- **WHEN** the Current Outfit folder has links to a shirt, a skin and `Radio`, and `Radio` is on the avatar
- **THEN** the bot sends the simulator no attach request

#### Scenario: Broken link
- **WHEN** the Current Outfit folder has a link to an object that is no longer in the inventory
- **THEN** the bot asks the simulator nothing for that link and restores the others

#### Scenario: Simulator does not bring it
- **WHEN** the bot has asked the simulator to attach `Radio` this way and the simulator does not show it within 30 seconds
- **THEN** the log has a line saying so, the bot does not ask again in this login, and the avatar stays connected

#### Scenario: After a teleport
- **WHEN** attachments were compared after a login and the avatar then teleports to another region
- **THEN** the bot does not read the Current Outfit folder again

#### Scenario: Logged in again after losing the session
- **WHEN** the session is lost, the bot logs in again, and 20 seconds have passed in the region
- **THEN** the bot compares the folder with the avatar again

#### Scenario: Teleported before the comparison
- **WHEN** the avatar teleports to another region ten seconds after the login, after the folder was read
- **THEN** the bot does not read the folder again, and compares it with the avatar and restores what is missing 20 seconds after it has entered that region, and not before

#### Scenario: Command during the wait
- **WHEN** `rslbot ctl attach Objects/Radio` is run ten seconds after the login and `Radio` is one of the objects the simulator did not bring
- **THEN** the command attaches `Radio` and is answered as usual, and the later comparison does not ask for `Radio` again

#### Scenario: The folder is read at the login
- **WHEN** the bot logs in where the simulator offers the outfit service and `restore_attachments` is on
- **THEN** the bot asks the grid for the Current Outfit folder when the avatar enters the region, and asks the simulator to attach nothing before 20 seconds have passed there
