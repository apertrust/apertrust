#!/usr/bin/env bash
# Apertrust, a free, non-destructive, cross-platform raw photo editor
# Copyright (C) 2026  Apertrust developers
#
# This program is free software: you can redistribute it and/or modify
# it under the terms of the GNU General Public License as published by
# the Free Software Foundation, either version 3 of the License, or
# (at your option) any later version.
#
# This program is distributed in the hope that it will be useful,
# but WITHOUT ANY WARRANTY; without even the implied warranty of
# MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
# GNU General Public License for more details.
#
# You should have received a copy of the GNU General Public License
# along with this program.  If not, see <http://www.gnu.org/licenses/>.

# The tests' issue, labelled `nightly-tests-failed` (decision 70), after a run of the test
# suite on main: the night's or a push's. A failed run opens it, naming the failed jobs and
# linking the run, or comments on the one open; so does a cancelled one, as a job that gets
# no runner is, since the tests did not run at that commit; a run that passes closes it.
#
#   tools/report-tests.sh RESULT WHAT
#
# RESULT is the tests' result, success, failure or cancelled; WHAT names the run in the issue, "The
# nightly tests" or "The tests of main at abc1234". GH_TOKEN and GH_REPO say where, RUN_ID,
# ATTEMPT and RUN_URL which run, as the workflows set them.
set -euo pipefail

usage() {
  echo "usage: tools/report-tests.sh success|failure|cancelled WHAT" >&2
  exit 2
}
(($# == 2)) || usage
result=$1
what=$2
case "$result" in
  success) ;;
  failure) title="Tests failed on main" outcome=failed ;;
  cancelled) title="Tests did not finish on main" outcome="were cancelled, most likely for want of a runner," ;;
  *) usage ;;
esac

label=nightly-tests-failed
issue=$(gh issue list --label "$label" --state open --limit 1 --json number --jq '.[0].number // empty')
if [ "$result" = success ]; then
  if [ -n "$issue" ]; then
    gh issue close "$issue" --comment "$what pass again: $RUN_URL"
  fi
  exit 0
fi
failed=$(gh api --paginate "repos/$GH_REPO/actions/runs/$RUN_ID/attempts/$ATTEMPT/jobs" \
  --jq '.jobs[] | select(.conclusion == "failure" or .conclusion == "timed_out" or .conclusion == "cancelled") | "- \(.name)"')
body=$(printf '%s %s on %s: %s\n\n%s\n' "$what" "$outcome" "$(date -u +%F)" "$RUN_URL" "$failed")
if [ -n "$issue" ]; then
  gh issue comment "$issue" --body "$body"
else
  gh issue create --title "$title" --label "$label" --body "$body"
fi
