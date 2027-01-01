# Changelog

## [2.5.0](https://github.com/jdx/demand/compare/v2.4.5...v2.5.0) - 2027-01-01

### Added

- Control live prompts and skip conditional wizard steps ([#322](https://github.com/jdx/demand/pull/322))

## [2.4.5](https://github.com/jdx/demand/compare/v2.4.4...v2.4.5) - 2026-12-31

### Fixed

- keep what is above a prompt when the terminal is resized ([#314](https://github.com/jdx/demand/pull/314))

## [2.4.4](https://github.com/jdx/demand/compare/v2.4.3...v2.4.4) - 2026-12-24

### Fixed

- *(deps)* update rust crate itertools to 0.16 ([#306](https://github.com/jdx/demand/pull/306))

### Other

- tell agents to end fix replies with a 👍 request ([#309](https://github.com/jdx/demand/pull/309))
- *(deps)* lock file maintenance ([#307](https://github.com/jdx/demand/pull/307))

## [2.4.3](https://github.com/jdx/demand/compare/v2.4.2...v2.4.3) - 2026-11-23

### Fixed

- *(select)* don't panic when the filter caret is on a multi-byte character ([#284](https://github.com/jdx/demand/pull/284))
- *(theme)* use black text on the base16 focused button ([#281](https://github.com/jdx/demand/pull/281))

## [2.4.2](https://github.com/jdx/demand/compare/v2.4.1...v2.4.2) - 2026-11-09

### Fixed

- *(theme)* make base16 follow the terminal palette ([#270](https://github.com/jdx/demand/pull/270))

### Other

- *(deps)* bump rio-vt to 0.5.29 ([#268](https://github.com/jdx/demand/pull/268))

## [2.4.1](https://github.com/jdx/demand/compare/v2.4.0...v2.4.1) - 2026-10-17

### Fixed

- clippy for all-targets, empty-filter selection perf, and input Ctrl-N/Ctrl-P ([#249](https://github.com/jdx/demand/pull/249))

### Other

- *(release-plz)* use the image's rust instead of dtolnay/rust-toolchain ([#250](https://github.com/jdx/demand/pull/250))

## [2.4.0](https://github.com/jdx/demand/compare/v2.3.0...v2.4.0) - 2026-10-07

### Added

- use Ctrl-N/Ctrl-P for vertical movement in lists ([#197](https://github.com/jdx/demand/pull/197))

### Fixed

- keep select pages on screen when option descriptions wrap ([#236](https://github.com/jdx/demand/pull/236))

### Other

- label release PRs with release ([#243](https://github.com/jdx/demand/pull/243))
- release on a seven-day cadence ([#242](https://github.com/jdx/demand/pull/242))
- Add a self-contained theme editor example ([#146](https://github.com/jdx/demand/pull/146))
- *(deps)* update jdx/mise-action action to v5 ([#241](https://github.com/jdx/demand/pull/241))
- *(deps)* lock file maintenance ([#240](https://github.com/jdx/demand/pull/240))
- add hk pre-commit hook ([#239](https://github.com/jdx/demand/pull/239))
- *(deps)* update dependency hk to latest ([#238](https://github.com/jdx/demand/pull/238))
- *(deps)* update release-plz/action digest to b8d6b54 ([#237](https://github.com/jdx/demand/pull/237))
- *(entire)* restore lower-cost trail findings
- *(entire)* commit claude session hooks
- *(entire)* commit codex session hooks
- *(entire)* store checkpoints in a private repository
- add GridSelect demo and refresh prompt recordings ([#233](https://github.com/jdx/demand/pull/233))

## [2.3.0](https://github.com/jdx/demand/compare/v2.2.0...v2.3.0) - 2026-09-25

### Added

- add GridSelect for choosing one column per row ([#231](https://github.com/jdx/demand/pull/231))

## [2.2.0](https://github.com/jdx/demand/compare/v2.1.0...v2.2.0) - 2026-09-24

### Added

- add Editor prompt for multi-line text ([#227](https://github.com/jdx/demand/pull/227))
- *(select)* update title and description while running ([#228](https://github.com/jdx/demand/pull/228))
- redraw only the lines of a prompt that changed ([#224](https://github.com/jdx/demand/pull/224))
- *(input)* add run_parsed to validate and parse in one step ([#226](https://github.com/jdx/demand/pull/226))
- *(input)* readline-style line editing ([#225](https://github.com/jdx/demand/pull/225))

### Fixed

- *(input)* place the caret correctly when the input row wraps ([#223](https://github.com/jdx/demand/pull/223))

### Other

- *(input)* kill a key-binding prompt that never submits ([#230](https://github.com/jdx/demand/pull/230))
- float jdx tools on latest without a release-age delay ([#222](https://github.com/jdx/demand/pull/222))
- *(deps)* upgrade mise.lock to lockfile format v2
- remove Entire trail runners ([#221](https://github.com/jdx/demand/pull/221))
- *(deps)* lock file maintenance ([#220](https://github.com/jdx/demand/pull/220))
- add entire trail runners ([#219](https://github.com/jdx/demand/pull/219))
- *(deps)* update dependency hk to v2 ([#217](https://github.com/jdx/demand/pull/217))
- remove entire and codex agent hooks
- lock tool versions with mise.lock ([#218](https://github.com/jdx/demand/pull/218))
- *(deps)* update dtolnay/rust-toolchain digest to 6bed076 ([#216](https://github.com/jdx/demand/pull/216))
- *(deps)* update dependency hk to v1.58.1 ([#215](https://github.com/jdx/demand/pull/215))
- *(deps)* update jdx/mise-action digest to c2a8761 ([#213](https://github.com/jdx/demand/pull/213))
- *(deps)* update dependency hk to v1.57.0 ([#214](https://github.com/jdx/demand/pull/214))
- add sponsor logos to readme ([#212](https://github.com/jdx/demand/pull/212))
- *(sponsors)* replace 37signals with omacom foundation ([#210](https://github.com/jdx/demand/pull/210))

## [2.1.0](https://github.com/jdx/demand/compare/v2.0.5...v2.1.0) - 2026-08-25

### Added

- add project logo ([#201](https://github.com/jdx/demand/pull/201))

### Fixed

- match space-separated filter terms ([#209](https://github.com/jdx/demand/pull/209))
- reset cursor_x when clearing filter on Escape ([#199](https://github.com/jdx/demand/pull/199))

### Other

- *(deps)* update dependency hk to v1.56.1 ([#208](https://github.com/jdx/demand/pull/208))
- *(deps)* update dtolnay/rust-toolchain digest to 4360b52 ([#206](https://github.com/jdx/demand/pull/206))
- *(deps)* update swatinem/rust-cache digest to 6323deb ([#207](https://github.com/jdx/demand/pull/207))
- *(deps)* update dependency hk to v1.55.0 ([#205](https://github.com/jdx/demand/pull/205))
- *(deps)* update dependency hk to v1.54.1 ([#204](https://github.com/jdx/demand/pull/204))
- *(deps)* update jdx/mise-action digest to 7e36c90 ([#203](https://github.com/jdx/demand/pull/203))
- *(deps)* update dependency hk to v1.54.0 ([#202](https://github.com/jdx/demand/pull/202))
- Migrate test terminal emulator from vt100 to rio-vt ([#198](https://github.com/jdx/demand/pull/198))

## [2.0.5](https://github.com/jdx/demand/compare/v2.0.4...v2.0.5) - 2026-07-26

### Fixed

- adapt selector layout after terminal resize ([#195](https://github.com/jdx/demand/pull/195))
- synchronize in-place prompt redraws ([#193](https://github.com/jdx/demand/pull/193))
- *(multiselect)* clear wrapped rows when redrawing ([#192](https://github.com/jdx/demand/pull/192))

### Other

- *(ci)* add cargo semver checks ([#196](https://github.com/jdx/demand/pull/196))

## [2.0.4](https://github.com/jdx/demand/compare/v2.0.3...v2.0.4) - 2026-07-25

### Fixed

- clear wrapped lines when redrawing a prompt ([#190](https://github.com/jdx/demand/pull/190))

## [2.0.3](https://github.com/jdx/demand/compare/v2.0.2...v2.0.3) - 2026-07-03

### Fixed

- *(deps)* update rust crate itertools to 0.15 ([#176](https://github.com/jdx/demand/pull/176))
- Enter in filtering mode now confirms selection in MultiSelect ([#165](https://github.com/jdx/demand/pull/165))

### Other

- *(deps)* update dependency hk to v1.49.0 ([#180](https://github.com/jdx/demand/pull/180))
- *(deps)* update dtolnay/rust-toolchain digest to 4be7066 ([#179](https://github.com/jdx/demand/pull/179))
- Update sponsor references for jdx.dev ([#178](https://github.com/jdx/demand/pull/178))
- *(deps)* update actions/checkout action to v7 ([#177](https://github.com/jdx/demand/pull/177))
- Enable Entire for Codex ([#175](https://github.com/jdx/demand/pull/175))
- *(deps)* update dependency hk to v1.48.0 ([#174](https://github.com/jdx/demand/pull/174))
- *(deps)* update jdx/mise-action digest to e6a8b39 ([#173](https://github.com/jdx/demand/pull/173))
- link to all sponsors ([#172](https://github.com/jdx/demand/pull/172))
- *(deps)* update release-plz/action digest to e879257 ([#171](https://github.com/jdx/demand/pull/171))
- *(deps)* update jdx/mise-action digest to dba1968 ([#168](https://github.com/jdx/demand/pull/168))
- *(deps)* update actions/checkout digest to df4cb1c ([#167](https://github.com/jdx/demand/pull/167))
- *(deps)* update dependency hk to v1.46.0 ([#169](https://github.com/jdx/demand/pull/169))

## [2.0.2](https://github.com/jdx/demand/compare/v2.0.1...v2.0.2) - 2026-05-17

### Fixed

- allow ArrowUp/ArrowDown/Space during filtering in multiselect ([#164](https://github.com/jdx/demand/pull/164))

### Other

- *(deps)* update rust crate ctor to v1 ([#163](https://github.com/jdx/demand/pull/163))
- *(deps)* update release-plz/action digest to 064f4d1 ([#160](https://github.com/jdx/demand/pull/160))
- *(deps)* update dependency hk to v1.45.0 ([#161](https://github.com/jdx/demand/pull/161))
- *(deps)* update rust crate ctor to 0.12 ([#159](https://github.com/jdx/demand/pull/159))

## [2.0.1](https://github.com/jdx/demand/compare/v2.0.0...v2.0.1) - 2026-05-05

### Fixed

- *(multiselect)* stop menu from drifting up on each keypress ([#156](https://github.com/jdx/demand/pull/156))

### Other

- *(deps)* update dependency hk to v1.43.0 ([#152](https://github.com/jdx/demand/pull/152))
- *(deps)* update rust crate ctor to 0.10 ([#153](https://github.com/jdx/demand/pull/153))
- *(deps)* update rust crate ctor to 0.9 ([#150](https://github.com/jdx/demand/pull/150))

## [2.0.0](https://github.com/jdx/demand/compare/v1.8.2...v2.0.0) - 2026-03-08

### Added

- *(input)* add mask_on_submit option ([#138](https://github.com/jdx/demand/pull/138))
- add Wizard component for multi-step wizard flows ([#127](https://github.com/jdx/demand/pull/127))

### Fixed

- add #[non_exhaustive] to Theme struct ([#139](https://github.com/jdx/demand/pull/139))

### Other

- make multiselect dialogue rendering more efficient ([#129](https://github.com/jdx/demand/pull/129))
- *(deps)* update dependency hk to v1.37.0 ([#137](https://github.com/jdx/demand/pull/137))
- *(deps)* update jdx/mise-action digest to e79ddf6 ([#136](https://github.com/jdx/demand/pull/136))
- *(deps)* update dependency cargo:cargo-release to v1 ([#135](https://github.com/jdx/demand/pull/135))
- *(deps)* update release-plz/action digest to f708778 ([#134](https://github.com/jdx/demand/pull/134))
- *(deps)* update actions/checkout action to v6 ([#133](https://github.com/jdx/demand/pull/133))
- *(deps)* update dependency hk to v1.36.0 ([#132](https://github.com/jdx/demand/pull/132))
- *(deps)* update actions/checkout digest to de0fac2 ([#131](https://github.com/jdx/demand/pull/131))
- *(deps)* pin dependencies ([#130](https://github.com/jdx/demand/pull/130))

## [1.8.2](https://github.com/jdx/demand/compare/v1.8.1...v1.8.2) - 2026-01-31

### Fixed

- improve non-TTY support, input parsing, and ambiguous key handling for confirm dialog ([#115](https://github.com/jdx/demand/pull/115))
- *(deps)* update rust crate signal-hook to 0.4 ([#124](https://github.com/jdx/demand/pull/124))

### Other

- add release-plz for automated releases ([#125](https://github.com/jdx/demand/pull/125))

## [1.8.1] - 2025-12-21

### Bug Fixes

- Select panics when ENTER is pressed with all options filtered out (#122)

## [1.8.0] - 2025-11-27

### Bug Fixes

- Add custom vhs Docker image and fix tasks for vhs recordings

### Documentation

- Add example for input autocompletion

### Features

- Add custom autocompleter api (#116)

### Miscellaneous Tasks

- Release demand version 1.8.0
- Losen git-cliff version

## [1.7.2] - 2025-09-30

### Bug Fixes

- Check stdin instead of stderr for TTY detection

### Miscellaneous Tasks

- Release demand version 1.7.2

## [1.7.1] - 2025-09-30

### Bug Fixes

- Support non-TTY input for automated testing (#113)
- Update rust crate console to 0.16 (#105)

### Miscellaneous Tasks

- Release demand version 1.7.1
- Fix uninlined_format_args linter errors

## [1.7.0] - 2025-05-02

### Bug Fixes

- Demand 1.6.4 clears screen on Select::run (#102)

### Features

- Set input default value (#103)
- Add validation input trait (#101)

### Miscellaneous Tasks

- Release demand version 1.7.0

### Refactor

- Remove `once_cell` dependency in favour of `std::sync::LazyLock` (#98)

## [1.6.5] - 2025-03-15

### Bug Fixes

- Prompt shows input history on every typed character (#95)

### Miscellaneous Tasks

- Release demand version 1.6.5
- Edition 2024 (#96)

## [1.6.4] - 2025-02-26

### Bug Fixes

- Clear entire screen instead of removing lines by widget height (#88)

### Documentation

- Align and fix doc comments (#92)

### Miscellaneous Tasks

- Release demand version 1.6.4

## [1.6.3] - 2025-02-17

### Bug Fixes

- Ctrl-c doesn't restore cursor after Select::run (#90)

### Miscellaneous Tasks

- Release demand version 1.6.3

## [1.6.2] - 2025-01-24

### Bug Fixes

- Add .DS_Store, .vscode to .gitignore (#86)
- White flash in select when filtering: true (#83)

### Features

- Add filtering option for multiselect (#85)

### Miscellaneous Tasks

- Release demand version 1.6.2

## [1.6.1] - 2025-01-07

### Bug Fixes

- Select with a specific option set as selected is not shown as selected in the output
- Update rust crate itertools to 0.14 (#79)

### Miscellaneous Tasks

- Release demand version 1.6.1
- Include specific files

## [1.6.0] - 2024-12-18

### Bug Fixes

- Ctrl-c doesn't restore cursor

### Features

- Use prettier cursor for select

### Miscellaneous Tasks

- Release demand version 1.6.0
- Bump mise tools

### Testing

- Run CI on windows/mac

## [1.5.0] - 2024-12-14

### Bug Fixes

- [select] arrow keys should work while filtering

### Features

- [select] allow left/right navigation on filter input
- [select] highlight matched characters when filtering

### Miscellaneous Tasks

- Release demand version 1.5.0

## [1.4.1] - 2024-12-11

### Bug Fixes

- Allow pressing enter to select

### Miscellaneous Tasks

- Release demand version 1.4.1

## [1.4.0] - 2024-12-11

### Features

- Added select descriptions, drop-in filtering, and fuzzy matching

### Miscellaneous Tasks

- Release demand version 1.4.0

## [1.3.0] - 2024-12-09

### Bug Fixes

- Use vhs Docker image to build screencasts (#61)

### Features

- Quit interactive menus with single-key shortcut escape

### Miscellaneous Tasks

- Release demand version 1.3.0

## [1.2.4] - 2024-06-02

### Bug Fixes

- [security] password input renders password on success (#60)

### Miscellaneous Tasks

- Release demand version 1.2.4

## [1.2.3] - 2024-05-23

### Miscellaneous Tasks

- Release demand version 1.2.3
- Update screen recordings (#58)
- Add example and docs for list (#56)

### Update

- Remove leading space from rendered output (#57)

## [1.2.2] - 2024-05-15

### Bug Fixes

- Multiselect clear when filtering
- Multiselect clear when change page
- Select clear when change page
- Select clear when filter could change size
- List clear when stop filtering
- Select not reseting cur page while filtering
- List clear when filtering, for running in spinner
- Multiselect making spinner flicker
- List help had dot while filtering
- Select making spinner flicker
- Input making spinner flicker
- Confirm making spinner flicker
- Select name going off screen
- List name being off screen sometimes
- Typo

### Features

- Multiselect show pages without description
- Show pages even when there is no descroption
- Render help when multiselect filtering
- Multiselect filter uses custom cursor
- Select help renders while filtering
- Select filter uses custom cursor
- SpinnerActionRunner.title now accepts into<string>

### Miscellaneous Tasks

- Release demand version 1.2.2
- Release demand version 1.2.1
- Update tests
- Add list to spinner prompts example
- Remove space that was really annoying me

## [1.2.0] - 2024-05-15

### Features

- Add dialog with variable buttons (#54)
- List (#51)

### Miscellaneous Tasks

- Release demand version 1.2.0

## [1.1.2] - 2024-04-27

### Miscellaneous Tasks

- Release demand version 1.1.2

## [1.1.1] - 2024-04-23

### Bug Fixes

- Clippy warnings
- Do not reveal whitespace when masked (#42)
- Remove unused variables from examples

### Features

- DemandOption no longer requires item to impl Display, Select and MultiSelect trait bounds updated to reflect that (#47)

### Miscellaneous Tasks

- Release demand version 1.1.1

## [1.1.0] - 2024-02-22

### Features

- Add input autocompletion (#39)

### Miscellaneous Tasks

- Release demand version 1.1.0
- Update example gifs
- Remove unnecessary println statements from examples

## [1.0.2] - 2024-02-15

### Bug Fixes

- Input - panics if charaters with more than one unicode points are used (#37)
- Input - always renders default prompt if inline (#33)

### Features

- Add input validation (#34)

### Miscellaneous Tasks

- Release demand version 1.0.2
- Update README.md

## [1.0.1] - 2024-01-25

### Miscellaneous Tasks

- Release demand version 1.0.1

## [1.0.0] - 2024-01-25

### Bug Fixes

- Input - remove unnecessary code (#26)
- Select - incorrect number of pages when filtering (#24)
- Input - set default prompt to '> ' (#20)
- Indent input by a space like the other inputs (#18)
- Input - handle arrow keys (#11)

### Features

- Spinner - expose SpinnerStyle and add example (#28)
- Input - add support for ctrl+w and ctrl-u (#27)
- Add tests to verify initial rendering (#25)
- Add themes dracula, catppuccin, base16 (#19)
- Implement spinner (#13)

### Miscellaneous Tasks

- Release demand version 1.0.0
- Add changelog via git-cliff (#29)
- Align and update examples (#14)

## [0.4.0] - 2024-01-18

### Bug Fixes

- Select might panic when filtering multi-page options (#5)

### Features

- Implement simple text input (#10)

### Miscellaneous Tasks

- Release demand version 0.4.0

## [0.3.0] - 2023-12-21

### Miscellaneous Tasks

- Release demand version 0.3.0

## [0.2.0] - 2023-12-21

### Miscellaneous Tasks

- Release demand version 0.2.0

## [0.1.1] - 2023-12-21

### Miscellaneous Tasks

- Release demand version 0.1.1

## [0.1.0] - 2023-12-21


