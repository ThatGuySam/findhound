# The two looks

Every native app can draw itself in two looks. **Swift** is the design of the SwiftUI
app. **shadcn** follows [shadcn/ui](https://ui.shadcn.com), New York v4 style with
the neutral theme. Each app rebuilds both as components in its own language.
Behavior, layout sizes and the words on screen are the same in both, unless a table
below says otherwise.

Sizes are in points. Read `rgb/%` as a color with that opacity.

## The setting

One choice, shared by all apps on a Mac.

| | |
| --- | --- |
| Setting row | `choice`, id `kit`, label Look, under Appearance |
| Values | `Swift` (default) and `shadcn`, written exactly like this |
| Saved as | `kit` in preferences.json, by [settings.py](../native/settings.py) |
| Read at start | Send `\tkit\n` to `finder palette`. The reply is the value, a newline and NUL. Ask before drawing the first window |
| Change it | `\tset\tkit\tshadcn\n`, like any setting. The reply holds all rows. Apply the `kit` row's value at once, without a restart |
| For pictures and tests | `FINDHOUND_KIT=shadcn` overrides what is saved |

An app that is already open does not follow a change made in another app until its
settings open or it starts again. Unknown values mean `Swift`.

Both looks follow the system's light and dark mode, and both skip movement when
Reduce Motion is on.

## Layout, in both looks

| Part | Size |
| --- | --- |
| Window | 760 × 600 to start, at least 560 × 320 |
| Search row | 52 high. Content starts 90 from the left, after the window's own buttons, and ends 12 from the right. Gaps of 10. A 1 px line below |
| List | 8 around it. Rows 50 high, touching. Group headings 30 high |
| Row | 10 at the sides, icon 28 × 28, gap 12, text, then room for four buttons, which is always kept free |
| Row text | Title on one line, details below it on one line, 2 apart |
| Bottom bar | 40 high, 18 left, 10 right, gaps of 14. A 1 px line above |
| Placeholders | 6 rows of 50, then the button. A 28 × 28 square, a bar 190 + (row × 67 mod 130) wide, and one 120 wide |

What each part shows:

- **Search row.** Magnifier, field with "Search conversations, projects and files",
  then buttons to clear (only with text), for recent searches and for settings.
- **Headings.** Only before anything is typed: Needs you, Open now, Today,
  Yesterday, Past week (up to 7 days), Past month, Older, Other. Needs you and Open now
  only count at the top. An open result further down goes by its date. If the groups
  are not in order, show none.
- **Row.** The icon of the app the result comes from. A project, section, site, device
  or file gets a symbol on a tile. Details start with a badge for Live in … (the palette calls it Open in …) or File
  missing, then source and tags joined by `  ·  `.
- **End of a row.** The date, as Today, Yesterday or 3 days ago. The selected row and
  the row under the pointer show their buttons there instead. Under the Today
  and Yesterday headings the date is left out.
- **Bottom bar.** The number of results on the left. On the right, what Return and
  Option-Return do, in words such as Open in Codex, and Actions with ⌘K. Each has
  its key caps and can be clicked.
- **Menus.** ⌘K and a right click list every action of a row in words. ⌘Y lists
  recent searches.

Selection, new results and scrolling to the selected row never animate. The rules in
[Opening and loading](../native/README.md#opening-and-loading) hold in both looks.
Hover only shows after the mouse moved, not when keys move rows under it.

## Swift look

The source is [Kit.swift](../native/swift/Sources/Findhound/Kit.swift). macOS mixes
these colors with a translucent window. The solid values are for toolkits without that.

| Token | Light | Dark | Used for |
| --- | --- | --- | --- |
| window | `#f6f6f6` | `#282828` | Background. In Swift, thick material over the desktop |
| primary | `#000000/85%` | `#ffffff/85%` | Titles and typed text |
| secondary | `#000000/50%` | `#ffffff/55%` | Header icons, key caps |
| quiet | primary × 68% | primary × 68% | Headings, details, dates, bottom bar |
| line | `#000000/10%` | `#ffffff/10%` | Separators |
| hover | primary × 5% | same | Row under the pointer |
| picked | primary × 10% | same | Selected row, `#e1e1e1` and `#3b3b3b` when solid |
| control | primary × 9% | same | Button under the pointer, key caps, tiles, placeholders |
| pressed | primary × 16% | same | Button while pressed |
| mark | `#ffcc00/30%` | `#ffd60a/30%` | Behind matched words |
| green | `#34c759` | `#30d158` | Open badge |
| orange | `#ff9500` | `#ff9f0a` | File missing badge |

The mark, green and orange are the macOS 15 system colors. Later versions change them
slightly, so use the system's own where the toolkit offers them.

A badge's text is its color mixed with 35% primary. Its background is the color
at 15%.

| Text | Font (San Francisco) |
| --- | --- |
| Search | 18 regular |
| Title | 13.5 medium |
| Details, dates | 11.5 regular |
| Headings | 11 semibold |
| Badge | 10.5 semibold, symbol 8 bold |
| Bottom bar | 12 medium, the count regular |
| Key cap | 11 medium |

| Component | Shape and states |
| --- | --- |
| Row | Radius 10, no border. 50 high, or 68 when words around the match stand between title and details, 12 regular |
| Icon button | 30 × 28, radius 7, 2 apart. Clear, then control on hover, pressed while down |
| Bottom bar button | 28 high, 6 at the sides, radius 7, same states |
| Key cap | At least 20 × 20, radius 5, control background. One cap per key |
| Badge | 16 high, 5 at the sides, radius 5, 3 between symbol and text |
| Tile | 28 × 28, radius 6.5, control background, symbol 13 medium in secondary |
| Placeholder | control color. The square has radius 6.5, bars are 9 and 7 high with round ends, 7 apart |
| Mark | Radius 3.5, sticks out 1.5 at the sides and 0.5 above and below |
| Empty and failed | Large symbol, title 17 bold, one line of text, then a button if there is something to do |
| Button label | 24 high, 8 at the sides, radius 7, 11.5 medium, thick material, 1 wide border in primary × 12%, 4 under the button and inside the window |
| Menus, settings | Standard macOS controls. Where a toolkit has none, draw them like macOS: menu radius 6 to 10, 24 high items, accent color behind the item under the pointer |

All corners are continuous (superellipse), like macOS draws them.

| Motion | |
| --- | --- |
| Button hover | 160 ms, `cubic-bezier(0.23, 1, 0.32, 1)` |
| Placeholders | Opacity 1 to 0.45 and back, 700 ms each way, ease in and out |
| Button label | After 300 ms, at once when moving on to the next button. Fades in 160 ms, 2 lower to its place |

Rows change color at once, in both directions. So do pressed buttons.

## shadcn look

Values come from the [shadcn/ui source](https://github.com/shadcn-ui/ui/tree/main/apps/v4/registry/new-york-v4/ui)
at commit `00d00f6a`, MIT licensed, with `rem` and Tailwind steps turned into points. Colors are the
[neutral theme](https://github.com/shadcn-ui/ui/blob/main/apps/v4/registry/themes.ts),
turned from oklch into sRGB. The shadcn website itself uses a slightly
different theme, so a screenshot of it won't match exactly.

shadcn has several styles. At this commit new projects start with rhea, the docs preview
nova and the website itself uses New York. This look is New York, the classic one. Keep
colors, corners and heights in tokens, so another style stays a small change.

### Colors

| Token | Light | Dark |
| --- | --- | --- |
| background | `#ffffff` | `#0a0a0a` |
| foreground | `#0a0a0a` | `#fafafa` |
| card, popover | `#ffffff` | `#171717` |
| card-foreground, popover-foreground | `#0a0a0a` | `#fafafa` |
| primary | `#171717` | `#e5e5e5` |
| primary-foreground | `#fafafa` | `#171717` |
| secondary, muted, accent | `#f5f5f5` | `#262626` |
| secondary-foreground, accent-foreground | `#171717` | `#fafafa` |
| muted-foreground | `#737373` | `#a1a1a1` |
| destructive | `#e7000b` | `#ff6467` |
| border | `#e5e5e5` | `#ffffff/10%` |
| input | `#e5e5e5` | `#ffffff/15%` |
| ring | `#a1a1a1` | `#737373` |

### Type, radius, shadow

The font is Geist or Inter on the web. Use the system font unless the toolkit ships one.

| Step | Size / line height |
| --- | --- |
| xs | 12 / 16 |
| sm | 14 / 20 |
| base | 16 / 24 |
| lg | 18 / 28 |

Weights are regular 400, medium 500 and semibold 600.

| Radius | |
| --- | --- |
| xs | 2 |
| sm | 6 |
| md | 8 |
| lg | 10 |
| xl | 14 |
| full | Half the height |

| Shadow | x, y, blur, spread, black |
| --- | --- |
| xs | 0 1 2 0, 5% |
| sm | 0 1 3 0, 10% and 0 1 2 -1, 10% |
| md | 0 4 6 -1, 10% and 0 2 4 -2, 10% |
| lg | 0 10 15 -3, 10% and 0 4 6 -4, 10% |

### Shared states

- **Keyboard focus.** The border turns to ring, with a 3 wide ring outside it in
  ring/50%. Only for the keyboard, never after a click.
- **Disabled.** 50% opacity and no pointer events.
- **Invalid.** Border destructive, ring destructive/20% in light and /40% in dark.
- **Icons.** 16 × 16 with 2 wide strokes, from [Lucide](https://lucide.dev).

### Motion

| | |
| --- | --- |
| Color, border, shadow and switch changes | 150 ms, `cubic-bezier(0.4, 0, 0.2, 1)` |
| Popover, menu, select, tooltip opens | 150 ms `ease`. Fade from 0, scale from 95%, slide 8 from the side of its trigger. It grows from the trigger's edge |
| The same closes | 150 ms `ease`. Fade to 0, scale to 95%, no slide |
| Dialog | As above in 200 ms, without the slide. The black/50% overlay fades |
| Sheet | Slides its full length, 500 ms in, 300 ms out, ease in and out |
| Accordion | Height, 200 ms ease out. The chevron turns 180° in 200 ms |
| Skeleton | Opacity 1 to 50% and back in 2 s, `cubic-bezier(0.4, 0, 0.6, 1)` |
| Spinner | One turn a second, linear |

The list itself is a Command, whose items change color at once.

### Where Findhound uses them

| Part | shadcn component and values |
| --- | --- |
| Window | background. The list sits on it directly, without a card |
| Search row | Command input: Lucide `search` 20 at 50% opacity, text 16 (Command uses 14, which is small in a 52 high row), placeholder muted-foreground, border line below |
| Header buttons | Button ghost, icon-sm: 32 × 32, radius md, icons `x`, `history`, `settings` in muted-foreground, foreground on hover |
| Heading | Command group heading: 12 medium, muted-foreground |
| Row | Command item: radius sm, selected accent, under the pointer accent/50% |
| Title and details | 14 medium in foreground, 12 regular in muted-foreground |
| Tile | Item media, icon variant: radius sm, 1 px border, muted, icon 16 |
| Open badge | Badge secondary with the app's one-color mark, 11, or a 6 wide dot, in `#22c55e`. 18 high here. On the selected row its background is the row buttons' hover |
| File missing badge | Badge outline, text in destructive, icon `triangle-alert` 12 |
| Mark | primary/15% in light and /25% in dark, radius 4. shadcn has none, so this keeps to its neutral colors |
| Row buttons | Button ghost, icon-sm: 32 × 32, 2 apart. On the selected row the hover is `#0a0a0a/8%` or `#ffffff/10%`, because accent would not show on accent |
| Bottom bar | Button ghost, xs: 24 high, 8 at the sides, 12 medium, muted-foreground |
| Key caps | Kbd: 20 high, at least 20 wide, 4 at the sides, radius sm, muted, 12 medium, muted-foreground. Kbd group: 4 apart |
| ⌘K, ⌘Y, right click | Dropdown menu, with the number keys as shortcuts and a label on top |
| Tooltips | Tooltip with its arrow, after 250 ms, at once when moving on to the next button |
| Preview (Swift app only) | Behind a border line. Title 14 semibold, details 12 muted-foreground. Places to open it: Button outline, sm, with the app's icon. Close and next match: ghost, icon-sm. The best match has accent/50% behind it and a 3 wide bar in primary |
| Placeholders | Skeleton: accent. The square has radius md, bars are 12 and 10 high with radius md |
| Search this device only | Button outline, sm |
| Empty and failed | Empty: icon on a 40 × 40 muted tile with radius lg, title 18 medium, text 14 muted-foreground, 8 apart, button 24 below |
| Settings | One Card per section, title 14 semibold, rows as horizontal Fields with separators |
| Settings choice | Select, sm. Look uses a Toggle group, outline |
| Settings switch | Switch |
| Settings button | Button outline, sm |
| Settings error | Field error: 14, destructive |

### Components

Build the ones above first. Then the rest, so the kit is complete enough to build the
next screen with. Draw them on one page that opens with `FINDHOUND_VIEW=kit`,
so each can be compared with the shadcn site.

| Component | Values |
| --- | --- |
| Button sizes | xs 24 high, 8 at the sides, 12, gap 4. sm 32, 12, 14, gap 6. default 36, 16, gap 8. lg 40, 24. Icon-only: 24, 32, 36, 40 square. Radius md, 14 medium |
| Button variants | default primary, hover /90%. destructive, white text, dark /60%, hover /90%. outline: border, background, shadow xs, hover accent, dark input/30% and hover input/50%. secondary, hover /80%. ghost: hover accent, dark accent/50%. link: primary, underlined on hover, 4 below |
| Button group | Buttons touch, share one border, and only the outer corners are round |
| Badge | Radius full, 8 at the sides, 2 above and below, 12 medium, gap 4. default, secondary, destructive, outline, ghost, link |
| Input | 36 high, 12 at the sides, 14, radius md, border input, shadow xs, dark background input/30%. Selected text is primary-foreground on primary |
| Input group | An Input with icons, text or buttons inside. The whole group shows the focus ring |
| Textarea | At least 64 high, 12 and 8 inside, otherwise like Input |
| Label, Field | 14 medium. Description 14 muted-foreground. 12 between label and control, 28 between fields |
| Checkbox | 16 × 16, radius 4, border input, shadow xs. Checked: primary with a 14 `check` in primary-foreground |
| Radio group | 16 circle, border input, shadow xs, 8 dot in primary, 12 apart |
| Switch | 32 × 18.4, thumb 16, moves 14. On primary, off input, dark off input/80%. Thumb background, in dark foreground when off and primary-foreground when on. sm is 24 × 14 with a 12 thumb |
| Slider | Track 6 high, muted. Range primary. Thumb 16, white, border primary, shadow sm, 4 wide ring/50% on hover |
| Progress | 8 high, primary/20%, bar primary |
| Toggle, Toggle group | 36, sm 32, lg 40 high. Hover muted, on accent. In a group the items touch like a Button group |
| Tabs | List 36 high, muted, radius lg, 3 inside. Tab radius md, 14 medium, foreground/60%. Active: background with shadow sm, dark input/30% with border input. Line variant: a 2 high foreground line below |
| Select | Trigger 36, sm 32 high, 12 at the sides, border input, `chevron-down` at 50%. Content like a menu. Item 8 left, 32 right, `check` on the right |
| Dropdown and context menu | popover, border, radius md, shadow md, 4 inside, at least 128 wide. Item 8 at the sides, 6 above and below, 14, radius sm, gap 8, selected accent. Label 14 medium. Separator 1 px, 4 above and below, edge to edge. Shortcut 12, muted-foreground, letter spacing 1.2, on the right. Checkbox and radio items start at 32. Submenus have shadow lg. Destructive items use destructive and /10% behind, dark /20% |
| Popover, Hover card | 288 and 256 wide, 16 inside, otherwise like a menu |
| Tooltip | foreground with text in background, 12, 12 at the sides, 6 above and below, radius md, a 10 square turned 45° with radius 2 as its arrow |
| Dialog, Alert dialog | background, border, radius lg, 24 inside, shadow lg, at most 512 wide, gap 16. Title 18 semibold. Close button at 16 from the corner, 70% opacity |
| Sheet, Drawer | From an edge, 384 wide or as high as needed, border on the inner edge, shadow lg |
| Card | card, border, radius xl, shadow sm, 24 inside and between parts |
| Item | Radius md, 16 inside, gap 16. sm: 16 and 12, gap 10. default, outline, muted at 50% |
| Alert | card, border, radius lg, 16 and 12 inside, 14. Title medium. Text muted-foreground |
| Accordion, Collapsible | Trigger 16 above and below, 14 medium, underlined on hover, `chevron-down`, border below all but the last |
| Avatar | 32, sm 24, lg 40, round. Letters 14 on muted. In a group they overlap by 8 with a 2 wide ring in background |
| Breadcrumb | 14, muted-foreground, `chevron-right` between, the last in foreground |
| Table | 14. Head 40 high, medium. Cells 8 inside, border between rows, hover muted/50% |
| Pagination | Ghost buttons, 4 apart, the current one outline |
| Separator | 1 px, border |
| Scroll area | Bar 10 wide with 1 inside, thumb border, radius full |
| Skeleton, Spinner | See Motion. Spinner is `loader-circle`, 16 |
| Toast (Sonner) | popover, border, radius lg. Slides in at the bottom right, stacks, and leaves after 4 s unless pointed at |
| Kbd, Empty, Command | As above |

### The rest of the catalog

Findhound does not use these yet. They belong to the kit all the same. Build them after
the components above.

| Token | Light | Dark |
| --- | --- | --- |
| chart-1 to chart-5 | `#d4d4d4` `#737373` `#525252` `#404040` `#262626` | same |
| sidebar | `#fafafa` | `#171717` |
| sidebar-foreground | `#0a0a0a` | `#fafafa` |
| sidebar-primary | `#171717` | `#1447e6` |
| sidebar-primary-foreground | `#fafafa` | `#fafafa` |
| sidebar-accent | `#f5f5f5` | `#262626` |
| sidebar-accent-foreground | `#171717` | `#fafafa` |
| sidebar-border | `#e5e5e5` | `#ffffff/10%` |
| sidebar-ring | `#a1a1a1` | `#737373` |

| Component | Values |
| --- | --- |
| Calendar | 12 inside, cells 32 × 32, weeks 8 apart. Month centered in a 32 high row, 14 medium, with ghost icon buttons at both ends. Weekdays 12.8, muted-foreground. Days are ghost buttons, regular. Today: accent, radius md. Chosen: primary with primary-foreground. A range has primary ends, an accent middle without corners, and round outer corners. Days of other months muted-foreground, disabled days at 50% |
| Date picker | Outline button with `calendar` and the date, which opens a Popover with a Calendar and no padding |
| Chart | 16:9. Text 12. Grid lines border/50%, axis text muted-foreground, series chart-1 to chart-5. Tooltip: background, border/50%, radius lg, 10 and 6 inside, shadow `0 20 25 -5` and `0 8 10 -6` at 10%, at least 128 wide, lines 6 apart, values in medium monospace digits, 10 square with radius 2 as the marker. Legend: 16 between items, 8 square with radius 2. Kinds: area, bar, line, pie, radar, radial |
| Carousel | One slide fills the width, 16 between slides. Round 32 outline buttons with `arrow-left` and `arrow-right`, 48 outside each edge, disabled at the ends. Arrow keys and dragging move it |
| Combobox | An Input group with `chevron-down` that filters while typing. The list is popover, radius md, foreground/10% outline, shadow md, at most 384 high, 100 ms. Items like Select. Group label 12 muted-foreground. Empty text 14 muted-foreground. Chosen values can be chips: 22 high, radius sm, muted, 12 medium, with a small `x` at 50% |
| Command dialog | A Command inside a Dialog without padding. Input 48 high, items 12 above and below |
| Input OTP | Joined boxes of 36 × 36, 14, border input, shadow xs, outer corners md. The active one has the focus ring and a 1 × 16 foreground caret that blinks once a second. A `minus` separates groups |
| Native select | Like Input, with `chevron-down` at 50%, 14 from the right. sm is 32 high |
| Form | A Field with its label, control, description and message. A wrong value turns label and message destructive and marks the control invalid |
| Menubar | 36 high, 4 inside and between, border, radius md, background, shadow xs. Triggers 14 medium, 8 and 4 inside, radius sm, accent when open. Menus at least 192 wide. With one open, moving to the next trigger opens that one |
| Navigation menu | Triggers 36 high, 16 at the sides, 14 medium, radius md, accent on hover, accent/50% when open, with a 12 `chevron-down` that turns in 300 ms. One panel 6 below, popover, border, radius md, shadow sm, scales from 90%. Content slides 208 sideways towards the new trigger while it fades. Links 8 inside, radius sm |
| Sidebar | 256 wide, 48 as icons, sidebar color, border on the inner edge. Opens and closes in 200 ms, linear, with ⌘B or its trigger. Groups 8 inside, label 32 high, 12 medium, sidebar-foreground/70%. Items 32 high (sm 28, lg 48), 8 inside, 4 apart, radius md, 14, icon 16, sidebar-accent on hover and medium text when active. Sub-items 28 high behind a 1 px line. Badge 20 high, 12 medium. Variants: sidebar, floating (radius lg, border, shadow sm), inset (content radius xl, 8 around) |
| Resizable | 1 px border line, which can be grabbed 4 wide. Optional handle 12 × 16, radius xs, border, with `grip-vertical` 10 |
| Message | Row with an 8 gap, 14. Avatar at least 32, at the bottom. Own messages on the right. Header and footer 12 medium, muted-foreground, 12 at the sides. Parts 10 apart |
| Bubble | At most 80% wide, radius xl, 12 and 8 inside, 14 with line height 1.625. Variants default, secondary, muted, tinted, outline, ghost and destructive. Tinted is `#e8e8e8`, in dark `#2e2e2e`. Reactions: a muted capsule that overlaps the edge by a quarter, with a 3 wide ring in card |
| Message scroller | Messages 32 apart. Follows new text while it is at the end. A round button 16 from the bottom goes to the end. It appears in 200 ms with `cubic-bezier(0.23, 1, 0.32, 1)` and leaves in 400 ms with `cubic-bezier(0.7, 0, 0.84, 0)`, from 95% and its own height lower |
| Marker | 14 muted-foreground with a 16 icon, 8 apart. The separator variant has a border line on both sides, the border variant one below |
| Attachment | card, border, radius xl, 14, 10 and 8 inside, at least 160 wide. Tile 40 with radius lg in muted. Name medium, details 12 muted-foreground. sm has a 32 tile and xs a 28 one. Not chosen yet: dashed border. Uploading: a shimmer runs over the name. Failed: border destructive/30%, tile destructive/10% |
| Aspect ratio, Direction | A box that keeps its proportions, and right-to-left layout. Use what the toolkit has |
