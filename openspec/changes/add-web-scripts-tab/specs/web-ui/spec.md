# Spec Delta

## MODIFIED Requirements

### Requirement: Tabs
The page SHALL have nine tabs, in this order: World, Local chat, IM, Groups, Dialogs, Inventory, Scripts, Console and Settings, and a tenth, Money, between Inventory and Scripts, while the web interface may pay (see "Money tab"). The Scripts tab is that of `web-scripts`. One tab SHALL be shown at a time, World when the page is opened without naming one. The tab shown SHALL be part of the page's address, so that loading the page again, a bookmark, and the browser's back and forward buttons lead to the same tab. Switching tabs SHALL NOT lose what the other tabs hold: text typed and not sent, the results of scans, the folders opened, the console's output, and whether the Dialogs tab shows its history, and the rows opened on the Scripts tab.

#### Scenario: First visit
- **WHEN** the page is opened at `/`
- **THEN** the World tab is shown

#### Scenario: Reload
- **WHEN** the operator is on the IM tab and loads the page again
- **THEN** the IM tab is shown

#### Scenario: Order of the tabs
- **WHEN** the page is opened and the web interface may not pay
- **THEN** the tabs are World, Local chat, IM, Groups, Dialogs, Inventory, Scripts, Console and Settings

#### Scenario: Order with Money
- **WHEN** the page is opened and the web interface may pay
- **THEN** the tabs are World, Local chat, IM, Groups, Dialogs, Inventory, Money, Scripts, Console and Settings

#### Scenario: Half-typed message
- **WHEN** the operator types a message on the Local chat tab, looks at the World tab and comes back
- **THEN** the typed text is still in the box

#### Scenario: Half-typed text of a text box
- **WHEN** the operator types into the box of a waiting text box on the Dialogs tab, looks at the World tab and comes back
- **THEN** the typed text is still in the box
