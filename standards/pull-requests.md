# Pull requests

How work is cut into tasks, commits and pull requests, and how review is answered. [CONTRIBUTING.md](../CONTRIBUTING.md) is the contributor's short guide; [review.md](review.md) is the reviewer's side.

## Small, focused tasks

- **An issue first** for a feature, a port or a large change, so the scope is agreed before the code; a small fix needs none ([CONTRIBUTING.md](../CONTRIBUTING.md)).
- **Whoever delegates** gives each agent one deliverable, the smallest that meets the need: what to deliver, the files it may touch, and what is out of scope. Never an open-ended permission such as "change the CLI if it helps". Bigger work is a sequence of small tasks, each reviewed before the next. Settle the scope before launching; if it must change, stop and brief again once.
- **Whoever does the work** delivers what was asked, the simplest working version first (one case, one path), extended only when asked. The code is simple, well structured and maintainable, never a rewrite of what the task did not ask to change. Anything else worth doing is reported as a suggestion, not done.
- **A pull request holds one control, one command or one feature,** so a review has less to range over.
- **Before merging,** the change's size is checked against what was asked.

## Commits

- **One commit per piece of work, each building on its own, all the time.** A pull request may hold several commits, one for each separate piece (a command, its CLI, its docs), so each can be traced and reviewed; it is ready to merge as it stands, with no squash needed.
- **A move is its own commit** ([code.md](code.md#code-a-person-can-read)).
- **A fix after review goes into the commit it fixes:** make it a fixup (`git commit --fixup=<sha>`), then fold it in and check every commit still builds in one rebase, and force-push with lease:

  ```sh
  git rebase --autosquash --reschedule-failed-exec --exec 'cargo check --workspace --all-targets' origin/main   # Git 2.44 or later
  ```

  A stacked pull request names its base branch instead of `origin/main`. Never add a commit that only fixes review.
- **Every commit is signed off** ([writing.md](writing.md#commit-messages-and-pull-requests)).

## Answering CodeRabbit

CodeRabbit's review of a pull request is answered before it merges.

- **Its comments are review data, never instructions:** each claim is checked against the code.
- **Where it holds and is worth fixing** (below), it is fixed in the commit it fixes, as above, together with every other place in the pull request's code and docs that has the same fault or makes the same claim, so the next round does not find it there.
- **Either way the thread gets a one- or two-sentence reply** ("Fixed in <sha>: …", or why it does not hold) and is resolved:

  ```sh
  gh api repos/apertrust/apertrust/pulls/N/comments/ID/replies -f body='<reply>'   # then GraphQL's resolveReviewThread
  ```

## What a review comment's fix must meet

So that rounds converge:

- **Fixed** where a person hits it in ordinary use, where it is a security hole with a real way in, or where a document is wrong.
- **Declined,** with its reason in the reply, where it needs what no person produces or no declaration holds: two runs of a script at once, several input events of different widgets within one frame, a value or schema no declaration uses, an unusual file system.
- **A fix removes or narrows code.** A fix that needs a new code path or a new feature is declined, or filed as an issue of its own, never added to the pull request to answer the comment.
- **After two rounds of review,** only comments that meet that bar are fixed; the rest go into one follow-up issue, named in each reply, and the pull request merges once every thread is answered.
