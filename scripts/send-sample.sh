#!/bin/sh
set -eu
: "${INFRAI_API_KEY:?set INFRAI_API_KEY}"
: "${REPORT_TO:?set REPORT_TO}"
cargo run --bin release-report -- examples/release-succeeded.json "$REPORT_TO"

