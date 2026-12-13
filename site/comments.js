const scriptTag = document.currentScript; // Must stay at the top level, used to place the widget where the <script> tag is

// ---------------------------------------------------------------------------
// Settings (values REQUIRED for the widget to work, keep them in quotes)
// ---------------------------------------------------------------------------
const CFG = {
    formId: '',
    sheetId: '',
    entry: {
        name: '',
        website: '',
        text: '',
        page: '',
        reply: ''
    },

    // Timestamps
    timezone: 0,
    daylightSavings: true,
    dstStart: ['March', 'Sunday', 2, 2],
    dstEnd: ['November', 'Sunday', 1, 2],

    // Misc
    commentsPerPage: 5,
    maxLength: 500,
    maxLengthName: 16,
    commentsOpen: true,
    collapsedReplies: false,
    longTimestamp: false,
    includeUrlParameters: false,
    fixRarebitIndexPage: false,

    // Word filter
    wordFilterOn: false,
    filterReplacement: '****',
    filteredWords: ['heck', 'dang'],

    // Text
    text: {
        widgetTitle: 'Comment',
        nameLabel: 'Name',
        websiteLabel: 'Link (Optional)',
        textLabel: 'Comment',
        submitLabel: 'Submit',
        loading: 'Loading...',
        noComments: 'No comments...',
        closed: 'Comments temporarily closed.',
        website: 'Website',
        replyButton: 'Reply',
        replying: 'Replying to',
        expandReplies: 'Show Replies',
        left: '<<',
        right: '>>'
    }
};

// ---------------------------------------------------------------------------
// Runtime state
// ---------------------------------------------------------------------------
const state = {
    page: 1,
    totalPages: 1,
    firstIdx: 1,
    lastIdx: 1,
    submitted: false,
    visibleComments: []
};

if (CFG.fixRarebitIndexPage) CFG.includeUrlParameters = true;

const MONTHS = ['january', 'february', 'march', 'april', 'may', 'june', 'july',
    'august', 'september', 'october', 'november', 'december'];
const WEEKDAYS = ['sunday', 'monday', 'tuesday', 'wednesday', 'thursday', 'friday', 'saturday'];

const monthIndex = (name) => {
    const i = MONTHS.indexOf(String(name).toLowerCase());
    return i === -1 ? undefined : i;
};
const weekdayIndex = (name) => {
    const i = WEEKDAYS.indexOf(String(name).toLowerCase());
    return i === -1 ? 0 : i;
};

// ---------------------------------------------------------------------------
// Word filter
// ---------------------------------------------------------------------------
const badWords = CFG.wordFilterOn
    ? new RegExp(String.raw`\b(${CFG.filteredWords.join('|')})\b`, 'ig')
    : null;

const clean = (str) => (badWords ? str.replace(badWords, CFG.filterReplacement) : str);

// ---------------------------------------------------------------------------
// Build the widget markup
// ---------------------------------------------------------------------------
const formFieldsMarkup = `
    <button type="button" id="c_widgetTitle" aria-expanded="false" aria-controls="c_formFields">${CFG.text.widgetTitle}</button>

    <div id="c_formFields" hidden>

    <div id="c_nameWrapper" class="c-inputWrapper">
        <label class="c-label c-nameLabel" for="entry.${CFG.entry.name}">${CFG.text.nameLabel}</label>
        <input class="c-input c-nameInput" name="entry.${CFG.entry.name}" id="entry.${CFG.entry.name}" type="text" maxlength="${CFG.maxLengthName}" required>
    </div>

    <div id="c_websiteWrapper" class="c-inputWrapper">
        <label class="c-label c-websiteLabel" for="entry.${CFG.entry.website}">${CFG.text.websiteLabel}</label>
        <input class="c-input c-websiteInput" name="entry.${CFG.entry.website}" id="entry.${CFG.entry.website}" type="url" pattern="https://.*">
    </div>

    <div id="c_textWrapper" class="c-inputWrapper">
        <label class="c-label c-textLabel" for="entry.${CFG.entry.text}">${CFG.text.textLabel}</label>
        <textarea class="c-input c-textInput" name="entry.${CFG.entry.text}" id="entry.${CFG.entry.text}" rows="4" cols="50"  maxlength="${CFG.maxLength}" required></textarea>
    </div>

    <input id="c_submitButton" name="c_submitButton" type="submit" value="${CFG.text.submitLabel}" disabled>
    </div>
`;

let root = document.getElementById('c_widget');
if (!root) {
    root = document.createElement('div');
    root.id = 'c_widget';
    const nextPrev = document.getElementById('nextprev');
    if (nextPrev) nextPrev.insertAdjacentElement('beforebegin', root); // Right before the element with id "nextprev"
    else if (scriptTag) scriptTag.insertAdjacentElement('afterend', root); // Fallback: right where the <script> tag is
    else document.body.appendChild(root); // Last fallback (defer/async/module)
}

root.innerHTML = `
    <div id="c_inputDiv">
        <form id="c_form" method="post" target="c_hiddenIframe" action="https://docs.google.com/forms/d/e/${CFG.formId}/formResponse"></form>
    </div>
    <div id="c_container">${CFG.text.loading}</div>
`;

const formEl = document.getElementById('c_form');
const listEl = document.getElementById('c_container');

if (CFG.commentsOpen) formEl.innerHTML = formFieldsMarkup;
else formEl.innerHTML = CFG.text.closed;

// A throwaway button stands in when comments are closed
const sendBtn = CFG.commentsOpen
    ? document.getElementById('c_submitButton')
    : document.createElement('button');

// ---------------------------------------------------------------------------
// Hidden inputs / helper elements
// ---------------------------------------------------------------------------
let pagePath = window.location.pathname;
if (CFG.includeUrlParameters) pagePath += window.location.search;
if (CFG.fixRarebitIndexPage && pagePath === '/') pagePath = '/?pg=1';

const makeHiddenInput = (entryId, value) => {
    const input = document.createElement('input');
    input.type = 'text';
    input.style.display = 'none';
    input.id = 'entry.' + entryId;
    input.name = input.id;
    if (value !== undefined) input.value = value;
    formEl.appendChild(input);
    return input;
};

makeHiddenInput(CFG.entry.page, pagePath);

const replyingLabel = document.createElement('span');
replyingLabel.id = 'c_replyingText';
replyingLabel.style.display = 'none';
(document.getElementById('c_formFields') || formEl).appendChild(replyingLabel);

const replyField = makeHiddenInput(CFG.entry.reply);

const hiddenFrame = document.createElement('iframe');
hiddenFrame.id = 'c_hiddenIframe';
hiddenFrame.name = 'c_hiddenIframe';
hiddenFrame.style.display = 'none';
formEl.appendChild(hiddenFrame);

// ---------------------------------------------------------------------------
// Events
// ---------------------------------------------------------------------------
formEl.addEventListener('submit', () => {
    sendBtn.disabled = true;
    state.submitted = true;
});

hiddenFrame.addEventListener('load', () => {
    if (state.submitted) afterSubmit();
});

const titleBtn = document.getElementById('c_widgetTitle');
if (titleBtn) {
    titleBtn.addEventListener('click', () => {
        const panel = document.getElementById('c_formFields');
        showForm(panel.hidden);
    });
}

function afterSubmit() {
    state.submitted = false;
    state.page = 1; // New comments appear at the top, so go back to the first page
    hiddenFrame.srcdoc = '';
    showForm(false); // Collapse the form after sending
    loadComments(); // Reload comments after submission
}

function showForm(open) {
    const panel = document.getElementById('c_formFields');
    if (!panel) return; // Comments are closed, there is no form
    panel.hidden = !open;
    document.getElementById('c_widgetTitle').setAttribute('aria-expanded', open);
}

// ---------------------------------------------------------------------------
// Fetching data
// ---------------------------------------------------------------------------
async function fetchSheet(url) {
    const response = await fetch(url);
    if (!response.ok) throw 'Could not find Google Sheet with that URL';
    const body = await response.text();
    if (!body) throw 'Invalid data pulled from sheet';
    return body;
}

async function loadComments() {
    // Reset the reply state
    replyingLabel.style.display = 'none';
    replyField.value = '';

    // Clear the input fields
    if (CFG.commentsOpen) {
        ['name', 'website', 'text'].forEach((key) => {
            document.getElementById(`entry.${CFG.entry[key]}`).value = '';
        });
    }

    const raw = await fetchSheet(`https://docs.google.com/spreadsheets/d/${CFG.sheetId}/gviz/tq?`);

    // Strip the wrapper Google puts around the JSON
    const json = JSON.parse(raw.split('\n')[1].replace(/google.visualization.Query.setResponse\(|\);/g, ''));
    const cols = json.table.cols;
    const rows = json.table.rows;
    const pageCol = cols.findIndex((col) => col.label == 'Page');

    const found = [];
    if (json.table.parsedNumHeaders > 0) { // Any comments in the sheet at all?
        rows.forEach((row) => {
            const pageCell = row.c[pageCol];
            const rowPage = pageCell ? pageCell.v : '';
            if (rowPage != pagePath) return;

            const entry = {};
            cols.forEach((col, idx) => {
                entry[col.label] = row.c[idx] ? row.c[idx].v : '';
            });
            entry.Timestamp2 = row.c[0].f;
            found.push(entry);
        });
    }

    if (found.length == 0 || Object.keys(found[0]).length < 2) {
        listEl.innerHTML = CFG.text.noComments;
    } else {
        renderComments(found);
    }

    sendBtn.disabled = false; // Everything is done, re-enable the submit button
}

// ---------------------------------------------------------------------------
// Rendering
// ---------------------------------------------------------------------------
function renderComments(all) {
    state.visibleComments = [];
    listEl.innerHTML = '';

    // Split replies from top-level comments
    const replies = all.filter((c) => c.Reply);
    const comments = all.filter((c) => !c.Reply);

    // Pagination values
    state.totalPages = Math.ceil(comments.length / CFG.commentsPerPage);
    state.page = Math.min(Math.max(state.page, 1), Math.max(state.totalPages, 1)); // Keep the page in range
    state.lastIdx = CFG.commentsPerPage * state.page;
    state.firstIdx = state.lastIdx - CFG.commentsPerPage;

    // Top-level comments, newest first
    comments.reverse().forEach((data, i) => {
        const node = buildComment(data);

        if (CFG.commentsOpen) {
            const btn = document.createElement('button');
            btn.innerHTML = CFG.text.replyButton;
            btn.value = node.id;
            btn.className = 'c-replyButton';
            btn.addEventListener('click', () => openReply(btn.value));
            node.appendChild(btn);
        }

        node.style.display = (i >= state.firstIdx && i < state.lastIdx) ? 'block' : 'none';
        node.className = 'c-comment';
        listEl.appendChild(node);
        state.visibleComments.push(document.getElementById(node.id));
    });

    // Replies
    replies.forEach((data) => {
        const node = buildComment(data);
        const parentId = data.Reply;
        const parentNode = document.getElementById(parentId);
        if (!parentNode) return;

        let holder = document.getElementById(parentId + '-replies');
        if (!holder) {
            holder = document.createElement('div');
            holder.id = parentId + '-replies';
            if (CFG.collapsedReplies) holder.style.display = 'none'; // Hidden by default when collapsed
            holder.className = 'c-replyContainer';
            parentNode.appendChild(holder);
        }
        node.className = 'c-reply';
        holder.appendChild(node);
    });

    // Buttons that expand collapsed replies
    if (CFG.collapsedReplies) {
        Array.from(document.getElementsByClassName('c-replyContainer')).forEach((holder) => {
            const owner = holder.parentElement;
            const btn = document.createElement('button');
            btn.innerHTML = CFG.text.expandReplies + ` (${holder.childNodes.length})`;
            btn.className = 'c-expandButton';
            btn.addEventListener('click', () => toggleReplies(owner.id));
            owner.insertBefore(btn, owner.lastChild);
        });
    }

    // Page buttons
    if (state.totalPages > 1) {
        const bar = document.createElement('div');
        bar.id = 'c_pagination';

        const makeNav = (id, dir, label, disabled) => {
            const btn = document.createElement('button');
            btn.innerHTML = label;
            btn.id = id;
            btn.name = dir;
            btn.disabled = disabled;
            btn.className = 'c-paginationButton';
            btn.addEventListener('click', () => goToPage(dir));
            bar.appendChild(btn);
        };

        makeNav('c_leftButton', 'left', CFG.text.left, state.page == 1); // Can't go before page 1
        makeNav('c_rightButton', 'right', CFG.text.right, state.page == state.totalPages); // Can't go past the last page

        listEl.appendChild(bar);
    }
}

// Returns the URL only if it is a real https:// link, otherwise an empty string
// (the form checks this in the browser, but anyone can post to the Google Form directly)
function safeHttpsUrl(value) {
    if (!value) return '';
    try {
        const parsed = new URL(String(value).trim());
        return parsed.protocol === 'https:' ? parsed.href : '';
    } catch (e) {
        return '';
    }
}

function buildComment(data) {
    const wrapper = document.createElement('div');

    const [longStamp, shortStamp] = formatTimestamp(data.Timestamp);
    const stamp = CFG.longTimestamp ? longStamp : shortStamp;

    // ID is Name + full timestamp
    wrapper.id = data.Name + '|--|' + data.Timestamp2;

    const heading = document.createElement('h3');
    heading.innerText = clean(data.Name);
    heading.className = 'c-name';
    wrapper.appendChild(heading);

    const when = document.createElement('span');
    when.innerText = stamp;
    when.className = 'c-timestamp';
    wrapper.appendChild(when);

    const safeUrl = safeHttpsUrl(data.Website);
    if (safeUrl) {
        const anchor = document.createElement('a');
        anchor.innerText = data.Website.replace(/^https:\/\/(www\.)?/, '').replace(/\/$/, '');
        anchor.href = safeUrl;
        anchor.rel = 'noopener noreferrer';
        anchor.className = 'c-site';
        wrapper.appendChild(anchor);
    }

    const body = document.createElement('p');
    body.innerText = clean(data.Text);
    body.className = 'c-text';
    wrapper.appendChild(body);

    return wrapper;
}

// ---------------------------------------------------------------------------
// Time handling
// ---------------------------------------------------------------------------
function formatTimestamp(raw) {
    const [y, mo, d, h, mi, s] = raw.split('(')[1].split(')')[0].split(',');
    const parsed = new Date(y, mo, d, h, mi, s);
    const shiftMinutes = (CFG.timezone * 60 + parsed.getTimezoneOffset()) * -1;
    let shifted = new Date(parsed.getTime() + shiftMinutes * 60 * 1000);
    if (CFG.daylightSavings) shifted = applyDST(shifted);
    const pad = (n) => String(n).padStart(2, '0');
    const dateText = `${pad(shifted.getDate())}-${pad(shifted.getMonth() + 1)}-${shifted.getFullYear()}`; // DD-MM-YYYY
    const timeText = `${pad(shifted.getHours())}:${pad(shifted.getMinutes())}:${pad(shifted.getSeconds())}`;
    return [`${dateText} ${timeText}`, dateText];}

function applyDST(date) {
    const [startMonth, startDay, startNth, startHour] = CFG.dstStart;
    const [endMonth, endDay, endNth, endHour] = CFG.dstEnd;
    const year = date.getFullYear();

    const begins = nthWeekday(weekdayIndex(startDay), startNth, new Date(year, monthIndex(startMonth), 1), startHour).getTime();
    const ends = nthWeekday(weekdayIndex(endDay), endNth, new Date(year, monthIndex(endMonth), 1), endHour).getTime();
    const now = date.getTime();

    if (now >= begins && now < ends) date.setHours(date.getHours() - 1);
    return date;
}

function nthWeekday(weekday, n, startDate, hour) {
    let seen = 0;
    const cursor = new Date(startDate);
    cursor.setDate(1);
    while (seen < n) {
        cursor.setDate(cursor.getDate() + 1);
        if (cursor.getDay() == weekday) seen++;
    }
    cursor.setHours(hour);
    return cursor;
}

// ---------------------------------------------------------------------------
// Interaction
// ---------------------------------------------------------------------------
const jumpLink = document.createElement('a');
jumpLink.href = '#c_inputDiv';

function openReply(id) {
    const panel = document.getElementById('c_formFields');
    const wasCollapsed = panel && panel.hidden;
    showForm(true);

    if (replyingLabel.style.display == 'none' || wasCollapsed) {
        replyingLabel.textContent = CFG.text.replying + ` ${id.split('|--|')[0]}...`;
        replyField.value = id;
        replyingLabel.style.display = 'block';
    } else {
        replyingLabel.textContent = '';
        replyField.value = '';
        replyingLabel.style.display = 'none';
    }
    jumpLink.click(); // Jump to the space to type
}

// Only reachable when collapsed replies are enabled
function toggleReplies(id) {
    const holder = document.getElementById(`${id}-replies`);
    holder.style.display = holder.style.display == 'none' ? 'block' : 'none';
}

function goToPage(direction) {
    const step = direction === 'left' ? -1 : direction === 'right' ? 1 : 0;
    const target = state.page + step;

    // Safety check, should never happen
    if (target > state.totalPages || target < 1) return;

    document.getElementById('c_leftButton').disabled = (target == 1);
    document.getElementById('c_rightButton').disabled = (target == state.totalPages);

    state.page = target;
    state.lastIdx = CFG.commentsPerPage * state.page;
    state.firstIdx = state.lastIdx - CFG.commentsPerPage;

    state.visibleComments.forEach((node, i) => {
        node.style.display = (i >= state.firstIdx && i < state.lastIdx) ? 'block' : 'none';
    });

    root.scrollIntoView({ block: 'start' }); // Return to the top of the comment section
}

loadComments(); // Run once on page load
