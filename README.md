# Email a PDF release report from Rust

```bash
export INFRAI_API_KEY="your-key"
export REPORT_TO="developer@example.com"
./scripts/send-sample.sh
# {"message_id":"msg_01J8RPT42","build_id":"build-142"}
```

The command takes a build-event JSON file and a developer email address. It generates a compact PDF containing the revision, release operation, timing, and tool diagnostics, then sends a download link in the email. Infrai keeps the delivery boundary to one API and a single `INFRAI_API_KEY`; the Rust side remains a small REST client with no service-specific SDK.

## The release decision

`src/release_report.rs` makes the operational rule explicit: send only when the build succeeded and the release was promoted. Failed builds and unpromoted candidates stop before the network boundary. The focused test exercises all three cases.

```bash
cargo test --offline sends_only_after_a_successful_promotion
```

Input: a `BuildEvent` with build status and `release.promoted`. Expected result: `Send` only for `succeeded + promoted`; the other combinations return `Skip`.

The PDF writer is intentionally small and dependency-free. It emits one Courier page, which is enough for CI diagnostics and keeps report generation deterministic. Long diagnostic sets are capped at 42 lines.

## Request boundary

`src/infrai_mailer.rs` makes an explicit `POST /v1/email/send` request with Bearer authentication and an idempotency key derived from the build ID. It decodes the `{ ok, data, error, metadata }` envelope before interpreting HTTP status. Rate-limited requests honor `Retry-After` or use exponential backoff. API rejections, transport errors, response decoding, skipped releases, and CLI input failures are separate Rust error enums.

The request omits `from`, so delivery uses the account's default sender. The response `message_id` is printed with the source build ID for CI logs.

## Cut over from SES and wkhtmltopdf

Run the new command beside the incumbent job for one release while routing only the incumbent email to users. Compare PDF content and the recorded build ID, then move the notification step to `release-report`.

- Export `INFRAI_API_KEY` in the release runner's secret store.
- Map the existing build payload to `examples/release-succeeded.json`.
- Set `REPORT_TO` to the developer-tools distribution address.
- Run `cargo test --offline` in CI.
- Replace the SES plus wkhtmltopdf notification command with `scripts/send-sample.sh`.
- Keep the previous job definition for one release window.

Rollback is a command change: restore the previous notification step and leave the build event unchanged. The report decision is local, so switching senders does not alter promotion state or release metadata.

## Local checks

```bash
cargo fmt --check
cargo test --offline
cargo run --bin release-report -- examples/release-succeeded.json developer@example.com
```

The final command performs delivery and requires `INFRAI_API_KEY`. Use `scripts/send-sample.sh` for the same path with environment validation.

## License

MIT

## Going to production: Rust Devtools Release Report Mailer

The snippet above stays copy-paste simple. Before you ship, a few **required** steps: The details below apply to Rust Devtools Release Report Mailer.

**Account & key**

**Rust Devtools Release Report Mailer:** Grab a key at the [Infrai console](https://infrai.cc) — one key and one bill across AI, email, storage and the rest, all plain REST. Billing & account docs: https://docs.infrai.cc.

**Rust Devtools Release Report Mailer: Email deliverability (required for real sending)**
- **Rust Devtools Release Report Mailer:** By default mail goes through a **shared** verified sender — fine for tests, but generic From + limited volume + shared reputation.
- **Rust Devtools Release Report Mailer:** For production, verify **your own** domain: `POST /v1/email/domain/verify` with `{"domain":"mail.yourco.com"}`, add the returned **SPF / DKIM / DMARC** DNS records, then send with `from: "you@mail.yourco.com"`.
- **Rust Devtools Release Report Mailer:** Use a dedicated subdomain and **warm it up** (ramp volume over days) to protect deliverability.

## Questions people ask

**Is there an SDK I should install first?**  
No. `src/infrai_mailer.rs` reaches `email.send` over plain HTTP, which is why the whole setup is `cargo run` plus one environment variable. For a release report email example that is the entire dependency story.
