---
name: zendesk-tickets
description: >-
  Help the user manage and triage Zendesk tickets via the read-only `zendesk-cli`
  tool. Use when the user asks about their assigned/open/pending tickets, wants
  help prioritizing, asks about tickets they're CC'd on or commented on, or asks
  for recent tickets about a product/topic. Translates the request into a Zendesk
  search query and runs `zendesk-cli search`.
---

# Managing Zendesk tickets with zendesk-cli

`zendesk-cli` is a **read-only** Zendesk CLI. You query tickets; you cannot
modify anything (no command exists to). Output is JSON by default — the stable
envelope below — so always parse the JSON rather than scraping text.

## The user's identity

If the API token is linked to **the user's own account**, Zendesk's `me` search
token resolves to them. **Prefer `me`** in queries for the user's own tickets
(`assignee:me`, `cc:me`, …) — it's self-documenting and survives a name/id change.

> Fallback: if `me` ever stops resolving correctly (e.g. the token is rotated to a
> different account), use the explicit id `251451552` instead.

For *other* people, use their name or email directly, e.g. `assignee:"Jane Doe"`.

## How to run it

```sh
zendesk-cli search "<query>"                 # JSON envelope (default)
zendesk-cli search "<query>" --per-page 100  # up to 100 results per page
zendesk-cli search "<query>" --cursor <TOKEN># next page (token from pagination.next)
zendesk-cli --format table search "<query>"  # human-readable table
```

The whole Zendesk query is a **single shell argument** — keep it inside one pair
of outer quotes and use inner `"…"` for multi-word values.

### The output envelope

```json
{
  "data":       [ /* raw ticket objects */ ],
  "pagination": { "next": "<token|null>", "prev": "<token|null>", "per_page": 100 },
  "meta":       { "count": 42, "result_ceiling": 1000 }
}
```

- **For counts/totals → read `meta.count`** (the server's total for the query). You do
  not need to fetch the tickets just to count them.
- **For the tickets themselves → read `data`** (raw Zendesk fields preserved:
  `id`, `subject`, `status`, `priority`, `assignee_id`, `requester_id`,
  `created_at`, `updated_at`, `due_at`, `tags`, …).
- **To get more than one page → pass `pagination.next` back via `--cursor`.**
  Search is capped at **1000 results / 10 pages**; for "how many" questions rely
  on `meta.count`, not on paging through everything.

## Playbook for the common requests

### "How many tickets do I have assigned, by state?"

`meta.count` is the answer per query. Run one search per status you care about:

```sh
zendesk-cli search "type:ticket assignee:me status:open"     # → meta.count
zendesk-cli search "type:ticket assignee:me status:pending"  # → meta.count
zendesk-cli search "type:ticket assignee:me status:hold"     # → meta.count
zendesk-cli search "type:ticket assignee:me status:new"      # → meta.count
```

Or a single "all unsolved" total (`status<solved` = new/open/pending/hold):

```sh
zendesk-cli search "type:ticket assignee:me status<solved"
```

Report the per-status numbers (and the total) from each `meta.count`.

### "Help me prioritize my tickets"

Fetch the open/unsolved set with the data needed to reason, ranked by priority:

```sh
zendesk-cli search "type:ticket assignee:me status<solved order_by:priority sort:desc" --per-page 100
```

Then reason over `data`: weigh `priority` (urgent > high > normal > low), how
overdue `due_at` is, how stale `updated_at` is, and `created_at` age. Present a
ranked shortlist with one-line justifications. (The CLI does no ranking — that
judgment is yours.)

### "Any ticket I follow / am CC'd on that needs attention?"

⚠️ **Zendesk search has no `follower:` keyword** — internal *followers* are not
searchable. The closest proxies are collaborators (`cc:`) and tickets the user
has commented on (`commenter:`):

```sh
zendesk-cli search "type:ticket cc:251451552 status<solved"        # cc: has no `me` token — use the id
zendesk-cli search "type:ticket commenter:me status<solved"        # commenter: accepts `me`
```

Note `cc:` does **not** accept the `me` token (only `assignee`, `submitter`, and
`commenter` do), so use the explicit id `251451552` for CC. Be explicit with the
user that these cover CC/collaborator and commenter, not the "followers" feature,
which this tool can't query.

### "Any new tickets about <product/topic X>?"

A bare term is full-text (matches subject/description/comments). Combine with a
recency bound; if the product is tagged, prefer the tag (more precise):

```sh
zendesk-cli search "type:ticket created>2026-05-16 productx"        # free-text
zendesk-cli search "type:ticket created>2026-05-16 tags:productx"   # tag-based (better)
zendesk-cli search "type:ticket created>7days tags:productx"        # relative window
```

## Zendesk search keyword cheatsheet (ticket search)

| Keyword | Accepts | Notes |
|---|---|---|
| `type:ticket` | — | Always include to restrict to tickets. |
| `status:` | `new` `open` `pending` `hold` `solved` `closed` | Ordered — `status<solved` = all unsolved. |
| `priority:` | `low` `normal` `high` `urgent` | Ordered — `priority>normal` = high/urgent. |
| `ticket_type:` | `question` `incident` `problem` `task` | |
| `assignee:` | name, email, id, `none`, `me` | Use `me` for the user (id `251451552` as fallback). |
| `requester:` | name, email, id, `none` | Who asked. No `me`. |
| `submitter:` | name, email, id, `none`, `me` | |
| `cc:` | name, email, id, `none` | Collaborators (closest thing to "followers"). **No `me`** — use id `251451552`. |
| `commenter:` | name, email, id, `none`, `me` | Anyone who commented. |
| `group:` | group name or id | |
| `organization:` | org name, id, `none` | |
| `tags:` | tag name or `none` | Repeat for OR: `tags:silver tags:bronze`. |
| `created:` `updated:` `solved:` `due_date:` | `YYYY-MM-DD`, ISO 8601, or relative (`4hours`, `7days`) | Use `<`/`>` for ranges. |
| `subject:` `description:` `comment:` | text | Free-text on that part. |
| `via:` | `mail` `chat` `phone` `web` … | Channel. |
| `has_attachment:` | `true` `false` | |

### Operator rules (important)

- **No space around operators:** `status:open` ✅, `status: open` ❌, `priority>normal` ✅.
- **Multiple fields = AND:** `status:open assignee:251451552` (both must hold).
- **Same field repeated = OR:** `tags:silver tags:bronze` (either tag).
- **No cross-field OR** in one query — run separate searches and merge results yourself.
- **Exclude with `-`:** `status:open -tags:spam`.
- **Exact phrase in quotes:** `subject:"upgrade account"`.
- **Prefix wildcard `*`:** `subject:photo*` (prefix only).
- **Ranking:** `order_by:` ∈ {`created`,`commented`,`priority`,`status`,`ticket_type`} with `sort:asc|desc`.
- **Date ranges:** combine two bounds — `created>2026-05-01 created<2026-05-08`.

## Guardrails

- This tool is read-only. If the user asks to *change* a ticket (reply, reassign,
  close, set priority…), explain you can only read — there is no write capability.
- Never ask for or echo the API token; it lives only in the CLI's config and is
  never needed to compose a query.
- Prefer JSON (`--format json`, the default) for reasoning; offer `--format table`
  only when the user wants something to eyeball.
