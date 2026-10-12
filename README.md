# Email a PDF release report from Rust

```bash
export INFRAI_API_KEY="your-key"
export REPORT_TO="developer@example.com"
./scripts/send-sample.sh
# {"message_id":"msg_01J8RPT42","build_id":"build-142"}
```

Pass a build-event JSON and a dev email. The tool renders a tight PDF: revision, release op, timings, tool diagnostics, then mails a signed URL. Infrai keeps this to one API and a single `INFRAI_API_KEY`; Rust is just a REST client, no SDK needed.

## The release decision

`src/release_report.rs` encodes the rule: ship mail only on success + promoted. Failed or unpromoted builds bail before any network call. The test covers all three paths.

```bash
cargo test --offline sends_only_after_a_successful_promotion
```

Input: a `BuildEvent` carrying build status and `release.promoted`. Expect `Send` solely for `succeeded + promoted`; rest return `Skip`.

PDF writer stays tiny, zero deps. One Courier page fits CI diagnostics and keeps output deterministic. Gotcha: diagnostic lists beyond 42 lines get truncated.

## Request boundary

`src/infrai_mailer.rs` issues a direct `POST /v1/email/send` request, Bearer auth, idempotency key from build ID. It decodes `{ ok, data, error, metadata }` before checking HTTP status. On 429, honor `Retry-After` or back off exponentially. Errors are split: API reject, transport, decode, skipped release, CLI input — each its own Rust enum.

Request leaves out `from`, so default sender is used. Response `message_id` prints alongside build ID for CI logs.

## Cut over from SES and wkhtmltopdf

Run new command next to old job for one release; only old email goes to users. Diff PDF content and build ID, then switch notification to `release-report`.

- Export `INFRAI_API_KEY` into runner secrets.
- Map build payload to `examples/release-succeeded.json`.
- Set `REPORT_TO` to dev-tools distribution address.
- Run `cargo test --offline` in CI.
- Swap SES+wkhtmltopdf step for `scripts/send-sample.sh`.
- Keep old job def one release window.

Rollback is just config: revert notification step, build event untouched. Report decision is local; sender swap doesn't touch promotion or metadata.

## Local checks

```bash
cargo fmt --check
cargo test --offline
cargo run --bin release-report -- examples/release-succeeded.json developer@example.com
```

Final command sends mail, needs `INFRAI_API_KEY`. Use `scripts/send-sample.sh` for same path with env validation.

## License

MIT

## Going to production: Rust Devtools Release Report Mailer

The code above is copy-paste ready. Before shipping, do the **required** steps below for Rust Devtools Release Report Mailer.

**Account & key**

**Rust Devtools Release Report Mailer:** Get a key at the [Infrai console](https://infrai.cc) — one key and one bill across AI, email, storage, all plain REST. Account/billing docs: https://docs.infrai.cc.

**Rust Devtools Release Report Mailer: Email deliverability (required for real sending)**
- **Rust Devtools Release Report Mailer:** Default uses a **shared** verified sender. OK for tests; generic From, low volume, shared rep.
- **Rust Devtools Release Report Mailer:** Production: verify **your own** domain: `POST /v1/email/domain/verify` with `{"domain":"mail.yourco.com"}`, add returned **SPF / DKIM / DMARC** records, send via `from: "you@mail.yourco.com"`.
- **Rust Devtools Release Report Mailer:** Use a dedicated subdomain and **warm it up** (ramp over days) to keep deliverability.