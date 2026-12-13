# Neocities Comment Widget: Google Form Setup

**Widget and original instructions by ayano** ([Virtual Observer](https://virtualobserver.moe/))
Original guide: https://virtualobserver.moe/ayano/comment-widget

This repository ships an adapted widget at `site/comments.js`. All of its settings live in the
single `CFG` object at the top of that file, and its styles are already part of
`site/style/style.css` — there is no separate CSS file to install.

> **Keep `site/comments.js` UTF-8.** Browsers fetch it as a script, and a copy saved as UTF-16
> is decoded as garbled text, so the script fails to parse.

## Requirements

- A Google account with enough Drive space for a form and a sheet.
- The response sheet must be public, as described below.
- The page must be allowed to fetch `docs.google.com`. New free Neocities accounts have a
  stricter Content-Security-Policy that can block this request; see the note at the top of the
  [original guide](https://virtualobserver.moe/ayano/comment-widget).

## 1. Create the form

1. In Google Drive, create a new form with any name.
2. Add five text questions with these exact, case-sensitive titles:
   - `Name`
   - `Website`
   - `Text`
   - `Page`
   - `Reply`
3. Marking `Name` and `Text` required is optional; the widget already requires both. Leave the
   other questions optional.
4. Optional: in **Responses**, open the three-dot menu and turn on email notifications.
5. Leave **Limit to 1 response**, email collection, and sign-in requirements off; the widget
   submits anonymously.

The question titles become the sheet's column headers, so avoid renaming them later.

## 2. Link it to a Sheet

1. In **Responses**, choose the response destination and create a new spreadsheet.
2. Open the sheet. Its first row should be headers for your five columns plus `Timestamp`;
   do not add a title row above them.
3. Keep `Timestamp` as the **first** column and leave it in the date/time format Google Forms
   created. The widget reads the first column's formatted value to build the comment IDs that
   replies link to.
4. The headers must include `Name`, `Website`, `Text`, `Page`, `Reply`, and `Timestamp` with
   those exact spellings and capitalization; extra columns are ignored. If `Timestamp` appears
   in another language, rename it to `Timestamp`; the widget looks that label up by name.
5. Go to **File > Share > Share with others**. Set General access to **Anyone with the link**,
   as **Viewer** only. Do not use Commenter or Editor.

## 3. Copy your IDs

**Form and entry IDs:** in the form's three-dot menu, choose **Get pre-filled link**. Type each
question's own title as its answer (`Name` in Name, and so on), click **Get link**, and copy
it. It looks like this:

```
https://docs.google.com/forms/d/e/FORM_ID/viewform?usp=pp_url&entry.111=Name&entry.222=Website&entry.333=Text&entry.444=Page&entry.555=Reply
```

- `FORM_ID` is the long ID between `/d/e/` and `/viewform`.
- The five numbers after `entry.` are the question IDs. Use only the digits, not `entry.`.

**Sheet ID:** copy it from the sheet's address:
`https://docs.google.com/spreadsheets/d/SHEET_ID/edit`

## 4. Fill in `CFG`

Open `site/comments.js` and replace the empty ID strings at the top. The relevant part of the
file looks like this:

```js
const CFG = {
    formId: 'FORM_ID',
    sheetId: 'SHEET_ID',
    entry: {
        name: '111',
        website: '222',
        text: '333',
        page: '444',
        reply: '555'
    },

    // ...optional settings follow
};
```

Use quotes around every ID; they are strings. Leave the rest of `CFG` alone for now. The old
`s_formId` / `comment-widget.js` instructions do not apply to this version of the widget.

After editing, rebuild with `--comments`; cubata copies the updated file to the build root
(see section 8).

## 5. Set the time zone

Comments are displayed in the zone configured here. If it is wrong, comments still load but
their dates are off.

```js
// inside CFG
timezone: 0,                              // UTC offset in hours, e.g. -5, 1, 5.5
daylightSavings: true,
dstStart: ['March', 'Sunday', 2, 2],      // [month, weekday, occurrence, hour]
dstEnd: ['November', 'Sunday', 1, 2],
```

- `timezone` is the offset from UTC in hours. `0` is UTC and Eastern Standard Time is `-5`.
- Set `daylightSavings` to `false` if your region does not use DST; the two arrays are then
  ignored.
- Each DST entry is `[month, weekday, occurrence, hour]`. Month and weekday names must be
  English (case does not matter), `occurrence` is the nth matching weekday of that month
  counted from 1, and `hour` uses a 24-hour clock.
- The defaults are the US rules: the second Sunday in March at 02:00 and the first Sunday in
  November at 02:00. Change them for your region.
- The code finds the nth weekday, so a "last Sunday of the month" rule cannot be expressed
  exactly. Pick the closest fixed occurrence that matches your region's rule.
- This only changes the displayed date/time. It does not rewrite the sheet or existing reply
  IDs.

## 6. Optional settings

All of these live in `CFG` next to the IDs. Defaults are shown.

| Setting | Default | Effect |
| --- | --- | --- |
| `commentsPerPage` | `5` | Number of top-level comments per page. Replies do not count; the `<<` / `>>` buttons only appear when there is more than one page. |
| `maxLength` | `500` | Maximum comment length enforced by the input field. |
| `maxLengthName` | `16` | Maximum name length enforced by the input field. |
| `commentsOpen` | `true` | `false` replaces the form with "Comments temporarily closed." and hides reply buttons, while still showing existing comments. Also turn off accepting responses in the Google Form to block direct submissions. |
| `collapsedReplies` | `false` | `true` hides replies behind a "Show Replies (n)" button. |
| `longTimestamp` | `false` | `false` shows only `DD-MM-YYYY`; `true` adds `HH:MM:SS`. |
| `includeUrlParameters` | `false` | `true` adds the URL's query string to the page identity, so `?page=2` is a separate thread. |
| `fixRarebitIndexPage` | `false` | Rarebit webcomic helper: forces `includeUrlParameters` and treats `/` as `/?pg=1`. |
| `wordFilterOn` | `false` | Enables the word filter on displayed names and comment text. |
| `filteredWords` | `['heck', 'dang']` | Terms replaced when the filter is on. They are joined into one case-insensitive whole-word regex, so use plain words. |
| `filterReplacement` | `'****'` | Replacement text for filtered words. |

The `text` block changes the widget's visible labels:

| Key | Default |
| --- | --- |
| `widgetTitle` | `'Comment'` |
| `nameLabel` | `'Name'` |
| `websiteLabel` | `'Link (Optional)'` |
| `textLabel` | `'Comment'` |
| `submitLabel` | `'Submit'` |
| `loading` | `'Loading...'` |
| `noComments` | `'No comments...'` |
| `closed` | `'Comments temporarily closed.'` |
| `replyButton` | `'Reply'` |
| `replying` | `'Replying to'` |
| `expandReplies` | `'Show Replies'` |
| `left` | `'<<'` |
| `right` | `'>>'` |

`CFG.text.website` also exists but is currently unused. A few labels are inserted as HTML, so
keep them plain text unless you intend markup there.

## 7. How pages are matched

The widget adds a hidden `Page` field containing `window.location.pathname` (and the query
string when `includeUrlParameters` is on). A comment is shown only on the exact page path it
was submitted from (plus the query string, if enabled). For cubata, a post at
`posts/hello.html` is matched as `/posts/hello.html`.

Consequences:

- Every page path has its own thread; renaming a page or changing its path starts a new thread.
- `includeUrlParameters` / `fixRarebitIndexPage` change the stored identity, so toggling them
  can make existing comments disappear from their pages.
- Do not fill the `Page` column by hand; the widget supplies it.

## 8. Put comments on the site

- Cubata's `--comments` flag copies `comments.js` from the source root to the build root and
  adds `<script src="../comments.js"></script>` to every post page (not root pages). The tag is
  relative to the post, so the browser loads `/comments.js`.
- When the build uses `--comments`, a plain `--upload` sends the copied file to the Neocities
  root. `--recent` includes `comments.js` when `--comments` is used.
- Builds without `--comments` do not copy the file. If `comments.js` is missing from the source
  root, cubata warns and still adds the tag; host the script yourself in that case.
- To add comments to a root page (`index.html`, `about.html`, ...), add
  `<script src="./comments.js"></script>` manually; root pages do not get the `--comments`
  tag.
- Placement: the widget uses an existing `#c_widget` element if present; otherwise it creates
  one and inserts it before `#nextprev` if that element exists, or right after the `<script>`
  tag. Keep the tag inside `<body>`. Add `<div id="c_widget"></div>` where you want the widget
  if you need to choose the location yourself.
- The styles are already in `site/style/style.css` under the `#c_widget`, `#c_*`, and `.c-*`
  selectors. If you copy the widget to another cubata, copy those rules and the `--main-*`
  variables they use; there is no separate CSS path to configure.

## 9. Test and troubleshoot

Test:

1. Open a post page with comments enabled, submit a comment, and confirm a new row appears in
   the sheet.
2. Refresh the page; the comment should appear below the post.
3. Reply to an existing comment and confirm the reply nests under it.

If something is wrong:

- **The widget stays on "Loading..."**: the sheet is not readable. Check `sheetId`, confirm
  **Anyone with the link** + **Viewer**, and make sure the host allows requests to
  `docs.google.com`.
- **Existing rows do not appear**: check the `Page` header and value, and confirm the page's
  pathname matches exactly. Check that the headers include `Name`, `Website`, `Text`, `Page`,
  `Reply`, and `Timestamp`, with `Timestamp` first and the headers in the first row.
- **Submitting does nothing**: recheck `formId` and the five `entry` IDs against the
  pre-filled link, and make sure the form still accepts responses.
- **A reply appears as a normal comment**: the `Reply` value must match the parent's ID,
  `Name|--|Timestamp`, exactly. Editing the sheet's timestamp column, headers, or column order
  can break this.
- **The website link is missing**: only `https://` URLs are accepted and rendered.
- **Dates are off**: fix the time-zone settings; see section 5.
- **Changes do not show up**: rebuild with `--comments` (cubata overwrites `site-built/comments.js`
  from the source) and re-upload; editing only the build copy is not enough.

Moderation: delete the offending row in the sheet.

---

**A note on old versions:** if you are migrating from the original `comment-widget.js`, copy
the old values into `CFG` (`formId`, `sheetId`, and the five `entry` IDs). The old `s_*`
constants no longer exist in this file.
