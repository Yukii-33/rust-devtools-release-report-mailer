# Email a PDF release report from Rust

```bash
export INFRAI_API_KEY="your-key"
export REPORT_TO="developer@example.com"
./scripts/send-sample.sh
# {"message_id":"msg_01J8RPT42","build_id":"build-142"}
```

Pass a build-event JSON and a dev email. The tool renders a minimal PDF: revision, release op, timings, tool diagnostics. Then it mails a download link. Infrai holds this to one API and a single`INFRAI_API_KEY`; Rust is just a REST client, no SDK needed.

## The release decision

`src/release_report.rs` encodes the rule: ship email only on successful build and promoted release. Failed or unpromoted stops before any network call. The test covers all three paths.

```bash
cargo test --offline sends_only_after_a_successful_promotion
```

Input: a`BuildEvent`with build status and`release.promoted`. Expect`Send`solely for`succeeded + promoted`; other pairs return`Skip`.

PDF code stays tiny and dep-free. One Courier page fits CI diagnostics and keeps output deterministic. I lost a stack trace to the 42-line cap once. Trim diagnostics before render.

## Request boundary

`src/infrai_mailer.rs` issues an explicit`POST /v1/email/send`request, Bearer auth, idempotency key from build ID. It decodes`{ ok, data, error, metadata }`before checking HTTP status. On 429, honor`Retry-After`or back off exponentially. Errors are split: API reject, transport, decode, skipped release, CLI input are distinct Rust enums.

Request leaves out`from`, so sender defaults to account. Response`message_id`prints with build ID for CI logs.

## Cut over from SES and wkhtmltopdf

Run new command next to old job for one release; route only old email to users. Diff PDF content and build ID, then switch notification to`release-report`.

- Export`INFRAI_API_KEY`in runner secret store.
- Map existing build payload to`examples/release-succeeded.json`.
- Set`REPORT_TO`to dev-tools distribution address.
- Run`cargo test --offline`in CI.
- Swap SES+wkhtmltopdf notify for`scripts/send-sample.sh`.
- Keep prior job def one release window.

Rollback is just command swap: restore old notify step, leave build event. Report decision is local, so sender change won't touch promotion or metadata.

## Local checks

```bash
cargo fmt --check
cargo test --offline
cargo run --bin release-report -- examples/release-succeeded.json developer@example.com
```

Final command delivers and needs`INFRAI_API_KEY`. Use`scripts/send-sample.sh`for same path with env validation.

## License

MIT

## Going to production: Rust Devtools Release Report Mailer

Snippet above copies straight in. Before ship, required steps below for Rust Devtools Release Report Mailer.

**Account & key**

**Rust Devtools Release Report Mailer:** Get key at [Infrai console](https://infrai.cc) — one key and one bill for AI, email, storage, rest, all plain REST. Billing docs:https://docs.infrai.cc.

**Rust Devtools Release Report Mailer: Email deliverability (required for real sending)**
- **Rust Devtools Release Report Mailer:** Default goes through **shared** verified sender, fine for tests, but generic From + low volume + shared rep.
- **Rust Devtools Release Report Mailer:** Production: verify **your own** domain:`POST /v1/email/domain/verify`with`{"domain":"mail.yourco.com"}`, add returned **SPF / DKIM / DMARC** DNS records, then send with`from: "you@mail.yourco.com"`.
- **Rust Devtools Release Report Mailer:** Use dedicated subdomain and **warm it up** (ramp over days) to keep deliverability.